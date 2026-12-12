use std::sync::Arc;

use campfire_common::DeclaredName;
use campfire_declarations::{BookError, Listed};
use campfire_script::{ApiBuilder, ApiVersion, CallError, Frame, Status, View};
use campfire_sim::Capability;
use campfire_values::Number;
use serde::Deserialize;

use crate::actions_effect::ActionsEffect;
use crate::listed_effect::effect_data::EffectData;
use crate::listed_effect::error::EffectError;
use crate::listed_effect::listed_spec::{ListedAt, ListedSpec};
use crate::listed_effect::{EffectResolveCx, EffectRuleCx, ListedEffect, ListedEffects};

/// `remove = {}`: the unit it applies to leaves the match as the tick ends, with no death, as a
/// timed life ends; nothing to a dead unit (capture-hack-and-sabotage.md, A sabotage is a cast
/// that spends its unit). It gives scripts no call, as a spawn's `duration_ms` and `ctx.kill`
/// end a unit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    clippy::empty_structs_with_brackets,
    reason = "serde reads a struct of braces from a table, and a unit struct from no value"
)]
pub struct RemoveEffectData {}

/// A listed removal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RemoveEffectSpec;

impl Listed for RemoveEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "remove";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn into_listed(self) -> Arc<dyn ListedEffect> {
        Arc::new(self)
    }

    fn api(_: &mut ApiBuilder<'_>) {}
}

impl ListedEffect for RemoveEffectData {
    fn needs(&self) -> Option<Capability> {
        None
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
        Ok(Arc::new(RemoveEffectSpec))
    }
}

impl ListedSpec for RemoveEffectSpec {
    fn queue(&self, at: ListedAt, frame: &mut Frame, _: &View) -> Result<(), CallError> {
        frame.queue(ActionsEffect::Remove {
            unit: at.unit(frame),
        });
        Ok(())
    }
}
