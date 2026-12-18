use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};

/// A light an effect pulses at its place (02-engine-core.md, A light pulse is a Bevy point light):
/// its color, an sRGB code of each channel from 0 to 1, lighting up to 1 plus `radius` world units
/// round it, rising to its full over `rise` steps, then falling over `fall`, gone at its end.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LightPulse {
    pub color: [f32; 3],
    pub radius: f32,
    pub rise: u32,
    pub fall: NonZeroU32,
}

impl LightPulse {
    /// Whether it holds: a color of each channel from 0 to 1 and a radius above 0, each finite.
    pub(crate) fn holds(&self) -> bool {
        self.color
            .iter()
            .all(|channel| (0.0..=1.0).contains(channel))
            && self.radius > 0.0
            && self.radius.is_finite()
    }
}
