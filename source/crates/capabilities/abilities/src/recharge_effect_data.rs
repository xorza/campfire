use std::sync::Arc;

use campfire_actions::{
    EffectData, EffectError, EffectResolveCx, EffectRuleCx, ListedAt, ListedEffect, ListedEffects,
    ListedSpec,
};
use campfire_common::DeclaredName;
use campfire_declarations::{BookError, Listed};
use campfire_script::{ApiBuilder, ApiVersion, CallError, Frame, Status, View};
use campfire_sim::Capability;
use campfire_values::Number;
use serde::Deserialize;

use crate::abilities_effect::AbilitiesEffect;

/// `recharge = {}`: the cooldown of each cast the unit it applies to holds starts again, on its
/// player's too for one its player keeps, as a sabotage restarts a building's powers; a charge is
/// kept, and a unit of no slots takes nothing (capture-hack-and-sabotage.md, A sabotage is a cast
/// that spends its unit). It gives scripts no call, as `ctx.cut_cooldown` changes a cooldown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    clippy::empty_structs_with_brackets,
    reason = "serde reads a struct of braces from a table, and a unit struct from no value"
)]
pub struct RechargeEffectData {}

/// A listed recharge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RechargeEffectSpec;

impl Listed for RechargeEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "recharge";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn into_listed(self) -> Arc<dyn ListedEffect> {
        Arc::new(self)
    }

    fn api(_: &mut ApiBuilder<'_>) {}
}

impl ListedEffect for RechargeEffectData {
    fn needs(&self) -> Option<Capability> {
        Some(Capability::Abilities)
    }

    fn numbers(&self) -> Vec<&Number> {
        Vec::new()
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

    fn resolve(&self, _: &mut dyn EffectResolveCx) -> Result<Arc<dyn ListedSpec>, EffectError> {
        Ok(Arc::new(RechargeEffectSpec))
    }
}

impl ListedSpec for RechargeEffectSpec {
    fn queue(&self, at: ListedAt, frame: &mut Frame, _: &View) -> Result<(), CallError> {
        frame.queue(AbilitiesEffect::Recharge {
            unit: at.unit(frame),
        });
        Ok(())
    }
}
