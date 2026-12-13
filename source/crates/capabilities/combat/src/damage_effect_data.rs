use std::sync::Arc;

use campfire_actions::{
    Amount, EffectData, EffectError, EffectResolveCx, EffectRuleCx, ListedAt, ListedEffect,
    ListedEffects, ListedSpec,
};
use campfire_common::DeclaredName;
use campfire_declarations::{BookError, Listed};
use campfire_math::Num;
use campfire_script::{
    ApiBuilder, CallError, CapabilityRefusal, Checked, Ctx, Frame, MemberDecl, Unit, View,
};
use campfire_script::{ApiVersion, Status};
use campfire_sim::{Capability, StableId};
use campfire_values::{DamageKind, DeathKind, Number};
use serde::Deserialize;

use crate::combat_effect::CombatEffect;
use crate::error::CombatRefusal;

/// `damage = { amount, kind, death }`: `amount` of `kind` damage, which joins the damage pass,
/// and kills of the death kind `death`, the mode's first when none (04-capabilities/combat.md, A
/// death has a kind).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DamageEffectData {
    pub amount: Number,
    pub kind: DeclaredName,
    pub death: Option<DeclaredName>,
}

/// A listed damage, its kinds resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DamageEffectSpec {
    amount: Amount,
    kind: DamageKind,
    death: DeathKind,
}

impl Listed for DamageEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "damage";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn into_listed(self) -> Arc<dyn ListedEffect> {
        Arc::new(self)
    }

    fn api(api: &mut ApiBuilder<'_>) {
        let damage = MemberDecl::call(
            "damage",
            &[
                &["unit", "kind", "amount"],
                &["unit", "kind", "amount", "source"],
            ],
            "deals `amount` of `kind`, one of the mode's `[combat] damage_kinds`, to `unit`, from \
             `source`, else from the acting unit",
        );
        api.call(
            damage,
            |ctx: &mut Ctx, unit: Unit, kind: DamageKind, amount: Num| {
                deal(ctx, &unit, kind, amount, None)
            },
        )
        .call(
            damage,
            |ctx: &mut Ctx, unit: Unit, kind: DamageKind, amount: Num, source: Unit| {
                deal(ctx, &unit, kind, amount, Some(source.id))
            },
        );
    }
}

/// Queues `amount`, not negative, of `kind` damage to `target`, from `source`, else from the
/// acting unit.
fn deal(
    ctx: &Ctx,
    target: &Unit,
    kind: DamageKind,
    amount: Num,
    source: Option<StableId>,
) -> Checked<()> {
    if amount < Num::ZERO {
        return Err(CombatRefusal::NegativeDamage.fail().into());
    }
    ctx.queue(CombatEffect::Damage {
        unit: target.id,
        amount,
        kind,
        death: DeathKind::FIRST,
        source,
    })
}

impl ListedEffect for DamageEffectData {
    fn needs(&self) -> Option<Capability> {
        Some(Capability::Combat)
    }

    fn numbers(&self) -> Vec<&Number> {
        vec![&self.amount]
    }

    fn durations(&self) -> Vec<&Number> {
        Vec::new()
    }

    fn counts(&self) -> Vec<&Number> {
        Vec::new()
    }

    fn modifier(&self) -> Option<&DeclaredName> {
        None
    }

    fn held(&self) -> Vec<&EffectData> {
        Vec::new()
    }

    fn takes_point(&self) -> bool {
        false
    }

    fn rule(&self, _: &dyn EffectRuleCx) -> Result<(), BookError> {
        Ok(())
    }

    fn resolve(&self, cx: &mut dyn EffectResolveCx) -> Result<Arc<dyn ListedSpec>, EffectError> {
        let death = match &self.death {
            None => DeathKind::FIRST,
            Some(death) => cx.names().named::<DeathKind>(death.as_str())?,
        };
        Ok(Arc::new(DamageEffectSpec {
            amount: cx.amount(&self.amount)?,
            kind: cx.names().named::<DamageKind>(self.kind.as_str())?,
            death,
        }))
    }
}

impl ListedSpec for DamageEffectSpec {
    fn queue(&self, at: ListedAt, frame: &mut Frame, _: &View) -> Result<(), CallError> {
        frame.queue(CombatEffect::Damage {
            unit: at.unit(frame),
            amount: self.amount.number(frame),
            kind: self.kind,
            death: self.death,
            source: None,
        });
        Ok(())
    }
}
