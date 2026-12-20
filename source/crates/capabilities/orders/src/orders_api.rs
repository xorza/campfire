use campfire_actions::{ActionsColumn, AttackAim};
use campfire_script::{
    ApiBuilder, CapabilityRefusal, Checked, Ctx, MemberDecl, RoleSet, ScriptPosition, Unit,
};
use campfire_sim::StableId;
use campfire_values::{Tag, UnitType};
use campfire_visibility::DataKind;

use crate::ai_data::AiData;
use crate::error::OrdersRefusal;
use crate::orders_effect::OrdersEffect;
use crate::priority_effect::PriorityEffect;
use crate::priority_set_id::PrioritySetId;
use crate::stance_effect::StanceEffect;
use crate::stance_id::StanceId;
use crate::unit_order::UnitOrder;

/// The script API of `orders`: the orders an AI gives the unit that thinks.
#[derive(Debug)]
pub struct OrdersApi;

impl OrdersApi {
    pub(crate) fn register(api: &mut ApiBuilder<'_>) {
        let order = |name, signature, description| {
            MemberDecl::call(name, signature, description).roles(RoleSet::AI)
        };
        api.call(
            order(
                "order_attack",
                &[&["target"]],
                "the unit that thinks attacks `target`, a living enemy that one of its weapons selects",
            ),
            |ctx: &mut Ctx, target: Unit| Self::attack(ctx, &target),
        )
        .call(
            order(
                "order_follow_path",
                &[&[]],
                "the unit that thinks drops its target and walks its path again",
            ),
            |ctx: &mut Ctx| ctx.queue(OrdersEffect(UnitOrder::FollowPath)),
        )
        .call(
            order(
                "order_move",
                &[&["position"]],
                "the unit that thinks drops its target and walks to `position`, within the map, off its path",
            ),
            |ctx: &mut Ctx, to: ScriptPosition| {
                let to = to.get();
                ctx.queue(OrdersEffect(UnitOrder::Move {
                    x: to.x,
                    z: to.z,
                    party: None,
                    pace: None,
                }))
            },
        )
        .call(
            order(
                "order_reset",
                &[&[]],
                "the unit that thinks drops its target and walks home, taking no order until there, where its pools fill",
            ),
            |ctx: &mut Ctx| ctx.queue(OrdersEffect(UnitOrder::Reset)),
        )
        .plan(order(
            "order_action",
            &[&["slot", "target"]],
            "the unit that thinks casts the action in its slot `slot` at `target`, as a player's action order does",
        ))
        .data::<AiData>(&[])
        .call(
            MemberDecl::mode_call(
                "set_stance",
                &[&["id", "stance"]],
                "the unit of the stable id `id`, one inside a container or made in the call too, \
                 holds back as the mode's `stance` says while it keeps the owner it has as the \
                 call ends; nothing for an id of no unit",
            ),
            |ctx: &mut Ctx, id: i64, stance: StanceId| {
                let Some(unit) = StableId::from_int(id) else {
                    return Ok(());
                };
                ctx.queue(StanceEffect { unit, id: stance })
            },
        );
        Self::register_priorities(api);
    }

    /// The calls that make the sets of target priorities and give a unit its set
    /// (04-capabilities/control.md, A unit may rank its targets by a set of priorities).
    fn register_priorities(api: &mut ApiBuilder<'_>) {
        api.call(
            MemberDecl::mode_call(
                "set_target_priority",
                &[&["set", "type", "priority"]],
                "the units of `type` take `priority` in the set of target priorities `set`, from 0 \
                 to 255: a scan of a unit of the set takes the greatest priority, less a point each \
                 step of the mode's `[target_priority]` of its distance, but at least 1, never one \
                 of 0",
            ),
            |ctx: &mut Ctx, set: i64, unit_type: UnitType, priority: i64| {
                let set = Self::priority_set(set)?;
                ctx.queue(PriorityEffect::Type {
                    set,
                    unit_type,
                    priority,
                })
            },
        )
        .call(
            MemberDecl::mode_call(
                "set_tag_target_priority",
                &[&["set", "tag", "priority"]],
                "the units of each type whose own tags hold `tag` take `priority` in the set of \
                 target priorities `set`, as `set_target_priority` gives a type's",
            ),
            |ctx: &mut Ctx, set: i64, tag: Tag, priority: i64| {
                let set = Self::priority_set(set)?;
                ctx.queue(PriorityEffect::Tag { set, tag, priority })
            },
        )
        .call(
            MemberDecl::mode_call(
                "set_default_target_priority",
                &[&["set", "priority"]],
                "the units of each type the set of target priorities `set` names none of take \
                 `priority`, 1 until set",
            ),
            |ctx: &mut Ctx, set: i64, priority: i64| {
                let set = Self::priority_set(set)?;
                ctx.queue(PriorityEffect::Default { set, priority })
            },
        )
        .call(
            MemberDecl::mode_call(
                "give_target_priorities",
                &[&["id", "set"]],
                "the unit of the stable id `id`, one inside a container too, ranks its targets by \
                 the set of target priorities `set`; nothing for an id of no unit",
            ),
            |ctx: &mut Ctx, id: i64, set: i64| {
                let set = Self::priority_set(set)?;
                let Some(unit) = StableId::from_int(id) else {
                    return Ok(());
                };
                ctx.queue(PriorityEffect::Give { unit, set })
            },
        );
    }

    /// The set of target priorities of the id `set`; a refusal past the sets a match holds.
    fn priority_set(set: i64) -> Checked<PrioritySetId> {
        PrioritySetId::from_int(set).ok_or_else(|| OrdersRefusal::NoPrioritySet.fail().into())
    }

    /// Queues an attack of the unit that thinks on `target`, a living enemy that one of its
    /// learned weapons selects, as the attack order of a player needs.
    fn attack(ctx: &Ctx, target: &Unit) -> Checked<()> {
        let view = ctx.view();
        let acting = ctx.acting().and_then(|id| view.unit(id));
        let unit = acting.expect("an AI's call acts as the unit that thinks");
        let (row, aimed) = (unit.admit(DataKind::Unit)?, target.admit(DataKind::Unit)?);
        let refusal = view.read_row(row, |ordered| {
            view.read_row(aimed, |aimed| {
                let relation = view.relation(ordered.team, aimed.team);
                if !aimed.alive || !relation.may_attack() {
                    return Some(OrdersRefusal::NotAnEnemy);
                }
                let armed = ActionsColumn::armed_against(view, row, ordered, aimed);
                (!armed).then_some(OrdersRefusal::NoAttack)
            })
        });
        if let Some(refusal) = refusal {
            return Err(refusal.fail().into());
        }
        ctx.queue(OrdersEffect(UnitOrder::Attack {
            aim: AttackAim::Enemy(target.id),
        }))
    }
}
