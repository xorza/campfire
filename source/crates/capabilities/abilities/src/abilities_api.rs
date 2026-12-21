use campfire_actions::{ActionRange, ActionTarget, ActionsColumn, Cut, SlotKind, SlotSelect};
use campfire_math::{Num, Vec3};
use campfire_script::{
    ApiBuilder, ApiVersion, CapabilityRefusal, Checked, Ctx, MemberDecl, RoleSet, ScriptCut,
    ScriptPosition, ScriptValue, ScriptWait, Status, Unit,
};
use campfire_values::{ActionId, Block, Rank, TagProperty};
use campfire_visibility::DataKind;

use crate::abilities_effect::AbilitiesEffect;
use crate::error::AbilitiesRefusal;
use crate::scripted_casts::ScriptedCast;

/// The script API of `abilities`: the values of a cast that the script API plans, and the
/// bookkeeping of cooldowns and charges.
#[derive(Debug)]
pub struct AbilitiesApi;

impl AbilitiesApi {
    pub(crate) fn register(api: &mut ApiBuilder<'_>) {
        let cast = |name, description| MemberDecl::value(name, description).roles(RoleSet::ACTION);
        let call = |name, signature, description| MemberDecl::call(name, signature, description);
        let cut = call(
            "scale_cooldowns",
            &[&["unit", "kind", "fraction"]],
            "takes `fraction` of what is left off the cooldowns of `unit`'s abilities in the slot kind `kind`",
        );
        api.call(
            cast(
                "range",
                "the ability's range at its rank in meters, `()` for a global one",
            ),
            |ctx: &mut Ctx| Ok(Self::range(ctx)),
        )
        .call(
            cast(
                "charged",
                "the share of its most a charged action charged, from 0 to 1",
            ),
            |ctx: &mut Ctx| Self::charge(ctx),
        )
        .call(
            cast("origin", "where the action's unit stood as it started"),
            |ctx: &mut Ctx| Self::origin(ctx),
        )
        .call(
            call(
                "cut_cooldown",
                &[&["unit", "action", "ms"]],
                "takes `ms` off the cooldown of `unit`'s action `action`, of the package that \
                 names the script",
            ),
            |ctx: &mut Ctx, unit: Unit, id: ActionId, ms: ScriptCut| {
                Self::reduce_cooldown(ctx, &unit, id, ms)
            },
        )
        .call(
            call(
                "set_cooldown",
                &[&["unit", "action", "ms"]],
                "sets the cooldown of `unit`'s action `action`, of the package that names the \
                 script, to end `ms` from the call, rounded up to whole ticks, at the call for 0",
            ),
            |ctx: &mut Ctx, unit: Unit, id: ActionId, ms: ScriptWait| {
                Self::set_cooldown(ctx, &unit, id, ms)
            },
        )
        .call(
            cut,
            |ctx: &mut Ctx, unit: Unit, kind: SlotKind, fraction: Num| {
                Self::reduce_cooldowns(ctx, &unit, kind, fraction)
            },
        )
        .call(
            call(
                "add_charge",
                &[&["unit", "action"]],
                "gives `unit`'s ability `action`, of the package that names the script, a charge, \
                 up to its most",
            ),
            |ctx: &mut Ctx, unit: Unit, action: ActionId| Self::add_charge(ctx, &unit, action),
        )
        .call(
            MemberDecl::mode_call(
                "learn",
                &[&["avatar", "slot"]],
                "the ability in `slot` a rank more, up to its last",
            ),
            |ctx: &mut Ctx, unit: Unit, slot: i64| Self::learn(ctx, &unit, slot),
        );
        Self::register_cast(api);
        api.tag_property(
            TagProperty::Blocks(Block::Cast),
            Status::Runs(ApiVersion::FIRST),
        );
    }

    /// The call that casts an ability at once, at nothing, at a point or at a unit.
    fn register_cast(api: &mut ApiBuilder<'_>) {
        let at_once = MemberDecl::mode_call(
            "cast",
            &[&["unit", "action"], &["unit", "action", "target"]],
            "`unit` casts its action `action`, of the package that names the script, at `target` \
             in the next Hit stage, whatever its cooldown, cost, range and `when`, and its \
             cooldown starts; a unit its tags keep from casting casts nothing",
        );
        api.call(at_once, |ctx: &mut Ctx, unit: Unit, action: ActionId| {
            Self::cast(ctx, &unit, action, ActionTarget::None)
        })
        .call(
            at_once,
            |ctx: &mut Ctx, unit: Unit, action: ActionId, target: ScriptPosition| {
                Self::cast(ctx, &unit, action, target.get().into())
            },
        )
        .call(
            at_once,
            |ctx: &mut Ctx, unit: Unit, action: ActionId, target: Unit| {
                Self::cast(ctx, &unit, action, target.id.into())
            },
        );
    }

    /// Where the running call's action's unit stood as the action started.
    fn origin(ctx: &Ctx) -> Checked<Vec3> {
        let start = ctx.frame().running().start();
        Ok(start
            .ok_or_else(|| AbilitiesRefusal::NoStart.fail())?
            .origin)
    }

    /// The share of its most the running call's charged action charged.
    fn charge(ctx: &Ctx) -> Checked<Num> {
        let start = ctx.frame().running().start();
        let start = start.ok_or_else(|| AbilitiesRefusal::NoStart.fail())?;
        Ok(start
            .charge
            .ok_or_else(|| AbilitiesRefusal::NotCharged.fail())?)
    }

    /// The range of the running call's action at its rank: meters, or `()` for a global one.
    fn range(ctx: &Ctx) -> ScriptValue {
        let (action, rank) = {
            let frame = ctx.frame();
            let action = frame
                .running()
                .action()
                .expect("an action's call has its action");
            (action, frame.running().rank())
        };
        match ActionsColumn::range(ctx.view(), action, rank) {
            ActionRange::Meters(meters) => ScriptValue::of(meters.get()),
            ActionRange::Global => ScriptValue::UNIT,
        }
    }

    /// Queues `ms` off the cooldown of `unit`'s action `action` of the package that names the
    /// script, which it holds.
    fn reduce_cooldown(ctx: &Ctx, unit: &Unit, action: ActionId, ms: ScriptCut) -> Checked<()> {
        Self::check_held(ctx, unit, action)?;
        let cut = ms.get();
        ctx.queue(AbilitiesEffect::CutCooldown {
            unit: unit.id,
            slots: SlotSelect::Action(action),
            cut: Cut::By(cut),
        })
    }

    /// Queues the cooldown of `unit`'s action `action` of the package that names the script,
    /// which it holds, to end `ms` from now.
    fn set_cooldown(ctx: &Ctx, unit: &Unit, action: ActionId, ms: ScriptWait) -> Checked<()> {
        Self::check_held_or_created(ctx, unit, action)?;
        ctx.queue(AbilitiesEffect::SetCooldown {
            unit: unit.id,
            action,
            left: ms.get(),
        })
    }

    /// Queues the cast at `target` of `unit`'s action `action` of the package that names the
    /// script, which it holds, and which casts at once at such a target.
    fn cast(ctx: &Ctx, unit: &Unit, action: ActionId, target: ActionTarget) -> Checked<()> {
        Self::check_held_or_created(ctx, unit, action)?;
        ActionsColumn::action(ctx.view(), action, |action| {
            if !action.casts_at_once() {
                Err(AbilitiesRefusal::NotAtOnce)
            } else if !action.aims_at(target) {
                Err(AbilitiesRefusal::OtherTarget)
            } else {
                Ok(())
            }
        })
        .map_err(AbilitiesRefusal::fail)?;
        ctx.queue(AbilitiesEffect::Cast(ScriptedCast {
            caster: unit.id,
            action,
            target,
        }))
    }

    /// Queues a charge more of `unit`'s action `action` of the package that names the script,
    /// which it holds and which has charges.
    fn add_charge(ctx: &Ctx, unit: &Unit, action: ActionId) -> Checked<()> {
        Self::check_held(ctx, unit, action)?;
        if !ActionsColumn::has_charges(ctx.view(), action) {
            return Err(AbilitiesRefusal::NoCharges.fail().into());
        }
        ctx.queue(AbilitiesEffect::AddCharge {
            unit: unit.id,
            action,
        })
    }

    /// Queues a rank more of the ability in `slot` of `unit`: one that has a rank above its
    /// rank, counting the ranks this call queued already.
    fn learn(ctx: &Ctx, unit: &Unit, slot: i64) -> Checked<()> {
        let slot = u8::try_from(slot)
            .ok()
            .ok_or_else(|| AbilitiesRefusal::NoAbilitySlot.fail())?;
        let slot_row = ActionsColumn::slot(ctx.view(), unit.admit(DataKind::Unit)?, slot)
            .ok_or_else(|| AbilitiesRefusal::NoAbilitySlot.fail())?;
        let effect = AbilitiesEffect::Learn {
            unit: unit.id,
            slot,
        };
        let mut frame = ctx.write()?;
        let queued = frame
            .queued::<AbilitiesEffect>()
            .filter(|&queued| *queued == effect)
            .count();
        if usize::from(Rank::count(slot_row.rank)) + queued >= usize::from(slot_row.ranks) {
            return Err(AbilitiesRefusal::MaxRank.fail().into());
        }
        frame.queue(effect);
        Ok(())
    }

    /// Refuses `action` unless `unit` holds it, or the call creates `unit`, which no view holds
    /// yet: what the call queues of it does nothing as it applies for one that holds no such action.
    fn check_held_or_created(ctx: &Ctx, unit: &Unit, action: ActionId) -> Checked<()> {
        if ctx.frame().creates(unit.id) {
            return Ok(());
        }
        Self::check_held(ctx, unit, action)
    }

    /// Refuses `action` unless `unit` holds it.
    fn check_held(ctx: &Ctx, unit: &Unit, action: ActionId) -> Checked<()> {
        if !ActionsColumn::holds(ctx.view(), unit.admit(DataKind::Unit)?, action) {
            return Err(AbilitiesRefusal::NotHeld.fail().into());
        }
        Ok(())
    }

    /// Queues `fraction` of what is left off the cooldowns of `unit`'s actions in `kind`.
    fn reduce_cooldowns(ctx: &Ctx, unit: &Unit, kind: SlotKind, fraction: Num) -> Checked<()> {
        if !(Num::ZERO..=Num::ONE).contains(&fraction) {
            return Err(AbilitiesRefusal::NotAFraction.fail().into());
        }
        ctx.queue(AbilitiesEffect::CutCooldown {
            unit: unit.id,
            slots: SlotSelect::Kind(kind),
            cut: Cut::Share(fraction),
        })
    }
}
