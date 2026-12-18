use std::f64::consts::TAU;
use std::time::Duration;

use bevy::ecs::component::Component;
use bevy::ecs::system::{Query, Res};
use bevy::math::{Quat, Vec3};
use bevy::time::Time;
use bevy::transform::components::Transform;
use campfire_client_files::{SwayFrame, SwayLook};

use crate::view::float_num::FloatNum;
use crate::view::view_clock::ViewClock;
use crate::view::view_dice::ViewDice;

/// On the root of a drawing whose look sways in the breeze (02-engine-core.md, A drawing sways in
/// the breeze): the frame its way is in, the axis its top leans about, toward its way, and its
/// lean and its swing in radians and its pace in radians a second, each drawn by its own factor.
/// A unit's drawing sways while it lives, by its glide; a client object's by `ObjectSway`.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct DrawingSway {
    frame: SwayFrame,
    axis: Vec3,
    lean: f32,
    swing: f32,
    pace: f32,
}

/// On the root of a client object that sways: its turn at rest, which its sway turns.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct ObjectSway {
    pub(crate) rest: Quat,
}

impl DrawingSway {
    /// The sway `look` gives a drawing, its lean, its swing and its pace each by a factor `dice`
    /// draw from 1 − spread/2 to 1 + spread/2, as `SwayClientUpdate::updateSway` draws them.
    pub(crate) fn new(look: &SwayLook, dice: &mut ViewDice) -> Self {
        let half = look.spread().float() / 2.0;
        let mut factor = || dice.between(1.0 - half, 1.0 + half);
        let [x, z] = look.toward().map(FloatNum::float);
        Self {
            frame: look.frame(),
            axis: Vec3::Y.cross(Vec3::new(x, 0.0, z)).normalize(),
            lean: look.lean().float() * factor(),
            swing: look.swing().float() * factor(),
            pace: std::f32::consts::TAU / look.period_s().float() * factor(),
        }
    }

    /// The turn of a drawing turned `rest` at rest, `elapsed` into the match: its top leant toward
    /// its way by its lean plus its swing times the cosine of its phase, in the world past `rest`
    /// or in its own frame before it.
    pub(crate) fn turn(&self, rest: Quat, elapsed: Duration) -> Quat {
        // The phase within a turn, which an f64 keeps exact to a match's end.
        let phase = (elapsed.as_secs_f64() * f64::from(self.pace)).rem_euclid(TAU) as f32;
        let lean = Quat::from_axis_angle(self.axis, self.lean + self.swing * phase.cos());
        match self.frame {
            SwayFrame::World => lean * rest,
            SwayFrame::Own => rest * lean,
        }
    }
}

impl ObjectSway {
    /// Turns each swaying client object by its sway at the time drawn.
    pub(crate) fn sway(
        time: Res<'_, Time<ViewClock>>,
        mut roots: Query<'_, '_, (&Self, &DrawingSway, &mut Transform)>,
    ) {
        let elapsed = time.elapsed();
        for (object, sway, mut transform) in &mut roots {
            transform.rotation = sway.turn(object.rest, elapsed);
        }
    }
}

#[cfg(test)]
mod tests;
