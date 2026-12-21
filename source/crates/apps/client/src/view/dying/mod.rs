//! How a drawing moves as its unit dies or falls, the client's alone, from the moment it saw the
//! death or the fall (12-client.md, A dying look may sink, collapse or fall).

use std::time::Duration;

use bevy::ecs::component::Component;
use bevy::math::{Quat, Vec3};

use crate::view::dying::topple_curve::ToppleCurve;
use crate::view::view_dice::ViewDice;

pub(crate) mod dying_play;
pub(crate) mod topple_curve;

/// On a drawing's root whose unit dies or falls: how it moves from `since`, by the match's clock,
/// which its glide adds to the spot it stands on.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct DyingDrawing {
    pub(crate) since: Duration,
    pub(crate) motion: DyingMotion,
}

/// How a dying drawing moves, each delay drawn as it started.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum DyingMotion {
    Sink(Sinking),
    Collapse(Collapsing),
    Topple(Toppling),
}

/// A sink: down at `rate` metres a second from `delay` seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Sinking {
    pub(crate) delay: f32,
    pub(crate) rate: f32,
}

/// A collapse: down at a speed growing by `gravity` metres a second each second from `delay`
/// seconds, shuddering, when it does, of the dice of `seed`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Collapsing {
    pub(crate) delay: f32,
    pub(crate) gravity: f32,
    pub(crate) shudder: Option<ShudderPlay>,
    pub(crate) seed: u64,
}

/// A shudder: within `distance` metres on each ground axis, to a place drawn anew each `every`
/// seconds, both above 0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ShudderPlay {
    pub(crate) every: f32,
    pub(crate) distance: f32,
}

/// A fall: about the level `axis`, by its curve's angle, then a sink.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Toppling {
    pub(crate) curve: ToppleCurve,
    pub(crate) axis: Vec3,
    pub(crate) sink: Option<Sinking>,
}

/// Where a dying drawing stands from its spot: moved by `offset` and turned by `tilt`, before the
/// way it faces.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct DyingPose {
    pub(crate) offset: Vec3,
    pub(crate) tilt: Quat,
}

impl DyingPose {
    /// The pose of a drawing that is not dying: where its spot is, as its spot faces.
    pub(crate) const STILL: Self = Self {
        offset: Vec3::ZERO,
        tilt: Quat::IDENTITY,
    };
}

impl DyingDrawing {
    /// Its pose at `now`, by the match's clock; still before its start.
    pub(crate) fn pose(&self, now: Duration) -> DyingPose {
        let age = now.saturating_sub(self.since).as_secs_f32();
        match self.motion {
            DyingMotion::Sink(sink) => DyingPose {
                offset: Vec3::NEG_Y * sink.depth(age),
                tilt: Quat::IDENTITY,
            },
            DyingMotion::Collapse(collapse) => DyingPose {
                offset: collapse.offset(age),
                tilt: Quat::IDENTITY,
            },
            DyingMotion::Topple(topple) => DyingPose {
                offset: Vec3::NEG_Y * topple.sink.map_or(0.0, |sink| sink.depth(age)),
                tilt: Quat::from_axis_angle(topple.axis, topple.curve.angle(age)),
            },
        }
    }
}

impl Sinking {
    /// How deep it sank `age` seconds after its start.
    fn depth(self, age: f32) -> f32 {
        self.rate * (age - self.delay).max(0.0)
    }
}

impl Collapsing {
    /// Its offset `age` seconds after its start: its shudder of the draw of the period `age`
    /// falls in, and its drop, half its gravity times the square of the time past its delay.
    fn offset(self, age: f32) -> Vec3 {
        let fallen = (age - self.delay).max(0.0);
        let drop = 0.5 * self.gravity * fallen * fallen;
        let [x, z] = self.shudder.map_or([0.0; 2], |shudder| {
            // A period's count, whole and at least 0, as an age of seconds never passes 2⁶⁴.
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a period's count of a finite age at least 0, which fits a u64"
            )]
            let period = (age / shudder.every) as u64;
            let mut dice = ViewDice::new(self.seed ^ period.wrapping_mul(SPREAD));
            [(); 2].map(|()| dice.between(-shudder.distance, shudder.distance))
        });
        Vec3::new(x, -drop, z)
    }
}

impl Toppling {
    /// The level axis a drawing that faces `yaw` radians about the vertical falls about, toward
    /// the way it faces: the vertical's cross product with that way, so a turn by a positive
    /// angle carries the top along it.
    pub(crate) fn axis(yaw: f32) -> Vec3 {
        let way = Quat::from_rotation_y(yaw) * Vec3::X;
        Vec3::Y.cross(way).normalize()
    }
}

/// The odd constant of Fibonacci hashing, 2⁶⁴ over the golden ratio, which spreads the seeds
/// of a collapse's periods apart.
const SPREAD: u64 = 0x9E37_79B9_7F4A_7C15;

#[cfg(test)]
mod tests;
