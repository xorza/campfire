use std::sync::Arc;

use campfire_actions::{
    Amount, EffectData, EffectError, EffectResolveCx, EffectRuleCx, ListedAt, ListedEffect,
    ListedEffects, ListedSpec,
};
use campfire_common::DeclaredName;
use campfire_declarations::{BookError, Listed};
use campfire_script::{ApiBuilder, ApiVersion, CallError, Frame, Status, View};
use campfire_sim::Capability;
use campfire_values::Number;
use serde::Deserialize;

use crate::power_outage::PowerOutage;
use crate::production_effect::ProductionEffect;

/// `outage = { duration_ms }`: the units of the player of the unit it applies to give no power for
/// `duration_ms`, so a player that uses any is short, as a sabotage of a power plant cuts its
/// player's power; an outage within another lasts to the later end, and a unit of no player, or a
/// mode that counts no power, takes none (capture-hack-and-sabotage.md, A sabotage cuts its
/// player's power). It gives scripts no call.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OutageEffectData {
    pub duration_ms: Number,
}

/// A listed outage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct OutageEffectSpec {
    duration: Amount,
}

impl Listed for OutageEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "outage";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn into_listed(self) -> Arc<dyn ListedEffect> {
        Arc::new(self)
    }

    fn api(_: &mut ApiBuilder<'_>) {}
}

impl ListedEffect for OutageEffectData {
    fn needs(&self) -> Option<Capability> {
        Some(Capability::Production)
    }

    fn numbers(&self) -> Vec<&Number> {
        self.durations()
    }

    fn durations(&self) -> Vec<&Number> {
        vec![&self.duration_ms]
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
        Ok(Arc::new(OutageEffectSpec {
            duration: cx.amount(&self.duration_ms)?,
        }))
    }
}

impl ListedSpec for OutageEffectSpec {
    fn queue(&self, at: ListedAt, frame: &mut Frame, view: &View) -> Result<(), CallError> {
        let Some(player) = view.row(at.unit(frame)).and_then(|row| row.owner) else {
            return Ok(());
        };
        let ends = frame
            .now()
            .after(self.duration.duration(frame, view.rate()));
        frame.queue(ProductionEffect::Outage {
            player,
            outage: PowerOutage::until(ends),
        });
        Ok(())
    }
}
