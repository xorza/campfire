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
use crate::tethered_end::TetheredEnd;

/// `end_tethered = { unit_type, end }`: each living unit of the type `unit_type` of the action's
/// package, of no delivery, that a `spawn` tethered to the unit it applies to ends as `end` says
/// (04-capabilities/actions.md, A remote charge waits for its maker). It gives scripts no call.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EndTetheredEffectData {
    pub unit_type: DeclaredName,
    pub end: TetheredEnd,
}

/// A listed end of the tethered, its type resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct EndTetheredEffectSpec {
    unit_type: UnitType,
    end: TetheredEnd,
}

impl Listed for EndTetheredEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "end_tethered";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn into_listed(self) -> Arc<dyn ListedEffect> {
        Arc::new(self)
    }

    fn api(_: &mut ApiBuilder<'_>) {}
}

impl ListedEffect for EndTetheredEffectData {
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
        Ok(Arc::new(EndTetheredEffectSpec {
            unit_type: cx.names().named::<UnitType>((
                TypeScope::of_package(cx.names().package()),
                self.unit_type.as_str(),
            ))?,
            end: self.end,
        }))
    }
}

impl ListedSpec for EndTetheredEffectSpec {
    fn queue(&self, at: ListedAt, frame: &mut Frame, _: &View) -> Result<(), CallError> {
        frame.queue(ActionsEffect::EndTethered {
            maker: at.unit(frame),
            unit_type: self.unit_type,
            end: self.end,
        });
        Ok(())
    }
}
