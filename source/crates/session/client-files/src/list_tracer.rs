use serde::{Deserialize, Serialize};

/// A tracer an effect fired at a target shoots (02-engine-core.md, A tracer is a streak toward the
/// target): a streak `length` world units long and `width` wide, of its color, an sRGB code of
/// each channel from 0 to 1, from the effect's place toward its target at `speed` world units a
/// second, fading out over `decay` of the time it takes to reach the target; shot by a play
/// with the chance `chance`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListTracer {
    pub length: f32,
    pub width: f32,
    pub color: [f32; 3],
    pub speed: f32,
    pub decay: f32,
    pub chance: f32,
}

impl ListTracer {
    /// Whether it holds: a length at least 0, a width, a speed and a decay above 0, a chance
    /// above 0 and at most 1, and a color of each channel from 0 to 1, each finite.
    pub(crate) fn holds(self) -> bool {
        let above = |value: f32| value > 0.0 && value.is_finite();
        self.length >= 0.0
            && self.length.is_finite()
            && above(self.width)
            && above(self.speed)
            && above(self.decay)
            && self.chance > 0.0
            && self.chance <= 1.0
            && self
                .color
                .iter()
                .all(|channel| (0.0..=1.0).contains(channel))
    }
}
