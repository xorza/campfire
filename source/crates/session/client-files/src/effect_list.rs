use bevy_math::{Quat, Vec3};
use campfire_common::DeclaredName;
use serde::{Deserialize, Serialize};

use crate::light_pulse::LightPulse;
use crate::list_scorch::ListScorch;
use crate::list_tracer::ListTracer;
use crate::spread::Spread;

/// An effect a weapon or a death plays: the particle systems it starts, each as its entry says,
/// in their order, the sounds it plays at its place, each by its name in the effects file
/// (02-engine-core.md, A sound is an effect), the strength it shakes the view by at its place
/// (02-engine-core.md, A shake is an effect's), the lights it pulses there (02-engine-core.md, A
/// light pulse is a Bevy point light), the scorches it marks the ground with there
/// (02-engine-core.md, A scorch is a mark of the ground), and the tracers it shoots toward its
/// target, played at one (02-engine-core.md, A tracer is a streak toward the target).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffectList {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub systems: Vec<ListedSystem>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sounds: Vec<DeclaredName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shake: Option<f32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pulses: Vec<LightPulse>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scorches: Vec<ListScorch>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tracers: Vec<ListTracer>,
}

/// A particle system an effect starts, `count` times: each at the effect's point plus `offset`,
/// turned as the effect's source when `orient_to_object`, plus a distance of `radius` at an angle
/// drawn about the vertical, and `height` above, or at the ground's height when `at_ground`;
/// turned by `rotation`; on the effect's object, moving with it, when `attach_to_object`; after
/// `delay` steps, rounded up, when it has one and its draw is not below 0, else after the
/// system's own; its emission volume's
/// radius the caller's when `callers_radius` and the caller gives one; and, when `ricochet`,
/// turned along the line from the effect's second object to its first. Distances are world units
/// on the engine's axes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListedSystem {
    pub system: DeclaredName,
    pub count: u32,
    pub offset: Vec3,
    pub radius: Spread,
    pub height: Spread,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delay: Option<Spread>,
    pub rotation: Quat,
    pub orient_to_object: bool,
    pub attach_to_object: bool,
    pub at_ground: bool,
    pub callers_radius: bool,
    pub ricochet: bool,
}

impl EffectList {
    /// Whether its shake, its pulses, its scorches and its tracers hold among `cells` cells of
    /// scorches: a shake above 0 and finite, and pulses, scorches and tracers that hold.
    pub(crate) fn holds(&self, cells: usize) -> bool {
        self.shake
            .is_none_or(|shake| shake > 0.0 && shake.is_finite())
            && self.pulses.iter().all(LightPulse::holds)
            && self.scorches.iter().all(|scorch| scorch.holds(cells))
            && self.tracers.iter().all(|tracer| tracer.holds())
    }
}

impl ListedSystem {
    /// Whether each of its numbers is finite.
    pub(crate) fn is_finite(&self) -> bool {
        self.offset.is_finite()
            && self.radius.is_finite()
            && self.height.is_finite()
            && self.delay.is_none_or(Spread::is_finite)
            && self.rotation.is_finite()
    }
}
