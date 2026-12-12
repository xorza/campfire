use std::sync::Arc;

use campfire_common::DeclaredName;
use campfire_declarations::{BookError, Listed};
use campfire_script::{ApiBuilder, ApiVersion, CallError, Frame, Status, View};
use campfire_sim::Capability;
use campfire_values::{Named, Number, TypeScope, UnitType};
use serde::Deserialize;

use crate::actions_effect::ActionsEffect;
use crate::listed_effect::effect_data::EffectData;
use crate::listed_effect::error::EffectError;
use crate::listed_effect::listed_spec::{ListedAt, ListedSpec};
use crate::listed_effect::{EffectResolveCx, EffectRuleCx, ListedEffect, ListedEffects};

/// `kill_tethered = { unit_type }`: each living unit of the type `unit_type` of the action's
/// package, of no delivery, that a `spawn` tethered to the unit it applies to dies, after the
/// tick's damage, so its death actions run, as Zero Hour's remote charges blow at their Colonel's
/// command (demolitions-and-mines.md, A remote charge waits for its maker). It gives scripts no
/// call.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KillTetheredEffectData {
    pub unit_type: DeclaredName,
}

/// A listed kill of the tethered, its type resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct KillTetheredEffectSpec {
    unit_type: UnitType,
}

impl Listed for KillTetheredEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "kill_tethered";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn into_listed(self) -> Arc<dyn ListedEffect> {
        Arc::new(self)
    }

    fn api(_: &mut ApiBuilder<'_>) {}
}

impl ListedEffect for KillTetheredEffectData {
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

    // A tethered unit is a spawn's, which no delivery is.
    fn rule(&self, cx: &dyn EffectRuleCx) -> Result<(), BookError> {
        match cx.package_type(&self.unit_type) {
            Some(unit) if !unit.delivers() => Ok(()),
            _ => Err(cx.unknown(UnitType::NAMES, &self.unit_type)),
        }
    }

    fn resolve(&self, cx: &mut dyn EffectResolveCx) -> Result<Arc<dyn ListedSpec>, EffectError> {
        Ok(Arc::new(KillTetheredEffectSpec {
            unit_type: cx.names().named::<UnitType>((
                TypeScope::of_package(cx.names().package()),
                self.unit_type.as_str(),
            ))?,
        }))
    }
}

impl ListedSpec for KillTetheredEffectSpec {
    fn queue(&self, at: ListedAt, frame: &mut Frame, _: &View) -> Result<(), CallError> {
        frame.queue(ActionsEffect::KillTethered {
            maker: at.unit(frame),
            unit_type: self.unit_type,
        });
        Ok(())
    }
}
