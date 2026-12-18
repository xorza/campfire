use campfire_values::PackagePath;
use serde::{Deserialize, Serialize};

use crate::material_extras::Blend;
use crate::particle_shape::ParticleShape;

/// What a system's particles draw (02-engine-core.md, A smudge bends what lies behind it): their
/// texture, in `blend`, in `shape`; or a smudge, each particle a square facing the camera, as
/// large as the particle and turned by its angle, that draws what lies behind it, tinted by the
/// particle's color, the middle of the square showing what lies behind a point of the square up
/// to `jitter` of its side from its middle along each of its sides, drawn anew each step, and
/// mixed in by the particle's alpha at its middle and by none at its edges.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ParticleDraw {
    Painted {
        texture: PackagePath,
        blend: Blend,
        shape: ParticleShape,
    },
    Smudge {
        jitter: f32,
    },
}

impl ParticleDraw {
    /// The most of its side a smudge's middle moves along each side, to the side's end.
    pub const MOST_JITTER: f32 = 0.5;

    /// The blend its particles draw in, none for a smudge, which mixes by its alpha.
    pub const fn blend(&self) -> Option<Blend> {
        match self {
            Self::Painted { blend, .. } => Some(*blend),
            Self::Smudge { .. } => None,
        }
    }

    /// Whether its shape holds, and a smudge's jitter is of 0 to `MOST_JITTER`.
    pub(crate) fn holds(&self) -> bool {
        match self {
            Self::Painted { shape, .. } => shape.holds(),
            Self::Smudge { jitter } => (0.0..=Self::MOST_JITTER).contains(jitter),
        }
    }
}
