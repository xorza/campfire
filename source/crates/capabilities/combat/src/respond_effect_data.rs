use campfire_actions::{
    EffectData, EffectError, EffectResolveCx, EffectRuleCx, ListedAt, ListedEffect, ListedEffects,
    ListedSpec,
};
use campfire_common::DeclaredName;
use campfire_declarations::{BookError, Listed};
use campfire_script::{ApiBuilder, ApiVersion, CallError, Frame, Status, View};
use campfire_sim::Capability;
use campfire_values::{DamageKind, Number};
use serde::Deserialize;

use crate::combat_effect::CombatEffect;

/// `respond = { kind }`: each response of the type of the unit it applies to that answers the
/// damage kind `kind`, one of the mode's, applies its modifiers from the acting unit as its limit
/// were spent, unless the unit holds one of them or of those that spend it, as Zero Hour's
/// `FlammableUpdate::tryToIgnite` sets an object aflame with no damage
/// (04-capabilities/combat.md, A response may be set off). It gives scripts no call.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RespondEffectData {
    pub kind: DeclaredName,
}

/// A listed respond, its kind resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RespondEffectSpec {
    kind: DamageKind,
}

impl Listed for RespondEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "respond";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn api(_: &mut ApiBuilder<'_>) {}
}

impl ListedEffect for RespondEffectData {
    fn needs(&self) -> Option<Capability> {
        Some(Capability::Combat)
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

    fn resolve(&self, cx: &mut dyn EffectResolveCx) -> Result<Box<dyn ListedSpec>, EffectError> {
        Ok(Box::new(RespondEffectSpec {
            kind: cx.names().try_named::<DamageKind>(self.kind.as_str())?,
        }))
    }
}

impl ListedSpec for RespondEffectSpec {
    fn queue(&self, at: ListedAt, frame: &mut Frame, _: &View) -> Result<(), CallError> {
        frame.queue(CombatEffect::Respond {
            unit: at.unit(),
            kind: self.kind,
        });
        Ok(())
    }
}
