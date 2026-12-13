use std::sync::Arc;

use campfire_actions::{
    EffectData, EffectError, EffectResolveCx, EffectRuleCx, ListedAt, ListedEffect, ListedEffects,
    ListedSpec,
};
use campfire_common::DeclaredName;
use campfire_declarations::{BookError, Listed};
use campfire_math::Distance;
use campfire_script::{ApiBuilder, ApiVersion, CallError, Frame, Status, View};
use campfire_sim::Capability;
use campfire_values::Number;
use serde::Deserialize;

use crate::vision_effect::VisionEffect;

/// `disguise = { reveal_range }`: the acting unit seen as the unit it applies to is seen, its type
/// and its team, which a team that may not attack that team does not take as an enemy, until a
/// detection of it by a team hostile to its own, or its attack target within `reveal_range` of
/// its place, ends it, as Zero Hour's Bomb Truck disguises itself
/// (04-capabilities/vision.md, A disguise is a look and a pass). It gives scripts no call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DisguiseEffectData {
    pub reveal_range: Option<Distance>,
}

impl Listed for DisguiseEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "disguise";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn into_listed(self) -> Arc<dyn ListedEffect> {
        Arc::new(self)
    }

    fn api(_: &mut ApiBuilder<'_>) {}
}

impl ListedEffect for DisguiseEffectData {
    fn needs(&self) -> Option<Capability> {
        Some(Capability::Vision)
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
        Ok(Arc::new(*self))
    }
}

impl ListedSpec for DisguiseEffectData {
    // A list of no acting unit, as a mode's, disguises none.
    fn queue(&self, at: ListedAt, frame: &mut Frame, _: &View) -> Result<(), CallError> {
        if let Some(unit) = frame.acting() {
            frame.queue(VisionEffect::Disguise {
                unit,
                of: at.unit(frame),
                reveal_range: self.reveal_range,
            });
        }
        Ok(())
    }
}
