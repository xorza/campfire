use std::num::NonZeroU8;

use serde::{Deserialize, Serialize};

/// The shape a painted system's particles draw in: each a square of its texture about its place,
/// facing the camera or lying on the ground, drawn `layers` times, each layer of one facing the
/// camera moved toward it by a tenth of the particle's size over `layers` more than the one
/// before; or all the system's particles alive, the oldest first, one strip facing the camera
/// through their places, each as wide as twice its size, which a lone particle draws as a square
/// facing `facing`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ParticleShape {
    Square {
        facing: ParticleFacing,
        layers: NonZeroU8,
    },
    Streak {
        facing: ParticleFacing,
    },
}

/// What a particle's square faces: the camera, or the sky, lying on the ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParticleFacing {
    Camera,
    Ground,
}

impl ParticleShape {
    /// The most layers a square draws in (`MAX_VOLUME_PARTICLE_DEPTH`).
    pub const MOST_LAYERS: u8 = 16;

    /// A square facing the camera, drawn once.
    pub const FACING: Self = Self::Square {
        facing: ParticleFacing::Camera,
        layers: NonZeroU8::MIN,
    };

    /// Whether it draws in at most `MOST_LAYERS` layers.
    pub(crate) const fn holds(self) -> bool {
        match self {
            Self::Square { layers, .. } => layers.get() <= Self::MOST_LAYERS,
            Self::Streak { .. } => true,
        }
    }
}
