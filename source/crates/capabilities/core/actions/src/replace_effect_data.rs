use std::sync::Arc;

use campfire_common::DeclaredName;
use campfire_declarations::{BookError, Listed, UnitTypeData};
use campfire_script::{ApiBuilder, ApiVersion, CallError, Frame, Status, View};
use campfire_sim::Capability;
use campfire_values::{Named, Number, TypeScope, UnitType};
use serde::Deserialize;

use crate::actions_effect::ActionsEffect;
use crate::listed_effect::effect_data::EffectData;
use crate::listed_effect::error::EffectError;
use crate::listed_effect::listed_spec::{ListedAt, ListedSpec};
use crate::listed_effect::{EffectResolveCx, EffectRuleCx, ListedEffect, ListedEffects};

/// `replace = { unit_type }`: the unit it applies to leaves the match as the tick ends, with no
/// death, and a unit of the type `unit_type` of the action's package spawns whole in its place, at
/// its facing, of its team and its owner, a box body among them, with no placement's checks, as
/// `ReplaceObjectUpgrade` makes its replacement at its object's matrix; nothing of a dead unit
/// (04-capabilities/actions.md, A replace is an effect). It gives scripts no call, as a spawn gives
/// none.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReplaceEffectData {
    pub unit_type: DeclaredName,
}

/// A listed replace, its type resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ReplaceEffectSpec {
    unit_type: UnitType,
}

impl Listed for ReplaceEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "replace";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn into_listed(self) -> Arc<dyn ListedEffect> {
        Arc::new(self)
    }

    fn api(_: &mut ApiBuilder<'_>) {}
}

impl ListedEffect for ReplaceEffectData {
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

    fn rule(&self, cx: &dyn EffectRuleCx) -> Result<(), BookError> {
        let replacing = cx.package_type(&self.unit_type);
        if replacing.is_none_or(UnitTypeData::delivers) {
            return Err(cx.unknown(UnitType::NAMES, &self.unit_type));
        }
        Ok(())
    }

    fn resolve(&self, cx: &mut dyn EffectResolveCx) -> Result<Box<dyn ListedSpec>, EffectError> {
        Ok(Box::new(ReplaceEffectSpec {
            unit_type: cx.names().named::<UnitType>((
                TypeScope::of_package(cx.names().package()),
                self.unit_type.as_str(),
            ))?,
        }))
    }
}

impl ListedSpec for ReplaceEffectSpec {
    fn queue(&self, at: ListedAt, frame: &mut Frame, _: &View) -> Result<(), CallError> {
        let id = frame.take_id();
        frame.queue(ActionsEffect::Replace {
            unit: at.unit(),
            id,
            unit_type: self.unit_type,
        });
        Ok(())
    }
}
