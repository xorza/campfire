use campfire_actions::{
    Amount, EffectData, EffectError, EffectResolveCx, EffectRule, EffectRuleCx, ListedAt,
    ListedEffect, ListedEffects, ListedSpec,
};
use campfire_common::DeclaredName;
use campfire_common::Ticks;
use campfire_declarations::{BookError, Listed};
use campfire_script::{
    ApiBuilder, Applies, CallError, CapabilityRefusal, Checked, Ctx, Frame, MemberDecl, ScriptMap,
    ScriptTicks, Unit, View,
};
use campfire_script::{ApiVersion, Status};
use campfire_sim::Capability;
use campfire_values::{ModifierId, Number};
use serde::Deserialize;

use crate::error::StatsRefusal;
use crate::given_params::GivenParams;
use crate::modifier_handle::ModifierHandle;
use crate::stats_call::StatsCall;
use crate::stats_column::StatsColumn;
use crate::stats_effect::StatsEffect;

/// `modifier = { id, duration_ms, duration_ms_max }`: a modifier of the action's package, from the
/// acting unit, for `duration_ms`, or a draw of whole ticks from it to `duration_ms_max`, of the
/// acting unit's sequence, as a spawn draws its life (04-capabilities/stats.md, A modifier's time
/// may be drawn).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModifierEffectData {
    pub id: DeclaredName,
    pub duration_ms: Option<Number>,
    #[serde(default)]
    pub duration_ms_max: Option<Number>,
}

/// A listed modifier, its names resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ModifierEffectSpec {
    id: ModifierId,
    duration: Option<ModifierTime>,
}

/// A listed modifier's time: its least and the most a draw reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ModifierTime {
    least: Amount,
    most: Option<Amount>,
}

impl Listed for ModifierEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "modifier";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn api(api: &mut ApiBuilder<'_>) {
        let add = MemberDecl::call(
            "add_modifier",
            &[
                &["unit", "id"],
                &["unit", "id", "duration_ms"],
                &["unit", "id", "given"],
                &["unit", "id", "duration_ms", "given"],
            ],
            "applies the modifier `id` of the package that names the script to `unit` from the \
             acting unit, with the call's action at its rank, which gives each param the modifier \
             reads and does not declare, but those `given` gives by name, each that the modifier \
             takes from its call, and returns its handle",
        )
        .applies(Applies::WithAction);
        api.call(add, |ctx: &mut Ctx, target: Unit, id: ModifierId| {
            add_modifier(ctx, &target, id, None, None)
        })
        .call(
            add,
            |ctx: &mut Ctx, target: Unit, id: ModifierId, ms: ScriptTicks| {
                add_modifier(ctx, &target, id, Some(ms.get()), None)
            },
        )
        .call(
            add,
            |ctx: &mut Ctx, target: Unit, id: ModifierId, given: ScriptMap| {
                add_modifier(ctx, &target, id, None, Some(&given))
            },
        )
        .call(
            add,
            |ctx: &mut Ctx, target: Unit, id: ModifierId, ms: ScriptTicks, given: ScriptMap| {
                add_modifier(ctx, &target, id, Some(ms.get()), Some(&given))
            },
        );
    }
}

/// Queues modifier `id` of the call's package on `target`, from the acting unit, for `duration`
/// when given, with the params `given` gives, and gives its handle; an error when the call's
/// action at its rank does not give a param `id` reads, or `given` does not give each param `id`
/// takes from its call as a number, and no other (04-capabilities/stats.md, A call may give a
/// modifier's params).
fn add_modifier(
    ctx: &Ctx,
    target: &Unit,
    id: ModifierId,
    duration: Option<Ticks>,
    given: Option<&ScriptMap>,
) -> Checked<ModifierHandle> {
    let mut values = Vec::with_capacity(given.map_or(0, |given| given.iter().len()));
    for (name, value) in given.into_iter().flat_map(ScriptMap::iter) {
        let value = value.as_num();
        values.push((
            name,
            value.ok_or_else(|| StatsRefusal::GivenNotNumber.fail())?,
        ));
    }
    let given = StatsColumn::given(ctx.view(), id, values)?;
    let mut frame = ctx.write()?;
    let (source, action, rank) = (
        frame.running().acting(),
        frame.running().action(),
        frame.running().rank(),
    );
    let call = StatsCall::of_mut(&mut frame);
    StatsColumn::check_way(ctx.view(), call, id, action, rank)?;
    let handle = StatsColumn::applied_handle(ctx.view(), call, target.id, id, source);
    frame.queue(StatsEffect::Add {
        target: target.id,
        id,
        duration,
        given,
    });
    Ok(handle)
}

impl ListedEffect for ModifierEffectData {
    fn needs(&self) -> Option<Capability> {
        Some(Capability::Stats)
    }

    fn numbers(&self) -> Vec<&Number> {
        self.durations()
    }

    fn durations(&self) -> Vec<&Number> {
        self.duration_ms
            .iter()
            .chain(&self.duration_ms_max)
            .collect()
    }

    fn counts(&self) -> Vec<&Number> {
        Vec::new()
    }

    fn modifier(&self) -> Option<&DeclaredName> {
        Some(&self.id)
    }

    fn held(&self) -> Vec<&EffectData> {
        Vec::new()
    }

    fn takes_point(&self) -> bool {
        false
    }

    /// A most is of a modifier of a least.
    fn rule(&self, cx: &dyn EffectRuleCx) -> Result<(), BookError> {
        if self.duration_ms.is_none() && self.duration_ms_max.is_some() {
            return Err(cx.fail(EffectRule::MaxAlone));
        }
        Ok(())
    }

    fn resolve(&self, cx: &mut dyn EffectResolveCx) -> Result<Box<dyn ListedSpec>, EffectError> {
        let duration = match &self.duration_ms {
            Some(least) => Some(ModifierTime {
                least: cx.amount(least)?,
                most: cx.amount_if(self.duration_ms_max.as_ref())?,
            }),
            None => None,
        };
        Ok(Box::new(ModifierEffectSpec {
            id: cx
                .names()
                .try_named::<ModifierId>((cx.names().package(), self.id.as_str()))?,
            duration,
        }))
    }
}

impl ListedSpec for ModifierEffectSpec {
    fn queue(&self, at: ListedAt, frame: &mut Frame, view: &View) -> Result<(), CallError> {
        let duration = self
            .duration
            .map(|time| time.least.drawn_duration(time.most, frame, view.rate()));
        frame.queue(StatsEffect::Add {
            target: at.unit(),
            id: self.id,
            duration,
            given: GivenParams::NONE,
        });
        Ok(())
    }
}
