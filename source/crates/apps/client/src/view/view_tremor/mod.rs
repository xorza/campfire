use std::f32::consts::TAU;

use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Res, ResMut};
use bevy::math::{EulerRot, Quat, Vec2, Vec3};
use bevy::time::Time;
use campfire_mode::{Cue, CueTremor};
use campfire_sim::MatchRate;

use crate::view::camera_rig::CameraRig;
use crate::view::float_num::FloatNum;
use crate::view::ground_heights::GroundHeights;
use crate::view::new_cues::NewCues;
use crate::view::step_clock::StepClock;
use crate::view::view_clock::ViewClock;
use crate::view::view_dice::ViewDice;
use crate::view::view_shake::ViewShake;

/// The tremors the match's scripts gave that still turn the view, and the turn they gave the camera
/// at their last step, about its right, its up and its back, as `CameraShakeSystemClass` turns one
/// (03-game-scripting.md, A script shakes the view).
#[derive(Resource, Debug)]
pub(crate) struct ViewTremor {
    tremors: Vec<Tremor>,
    clock: StepClock,
    turn: Vec3,
    dice: ViewDice,
}

/// A tremor: its place over the ground, its angle in radians, how long it lasted of its time, in
/// seconds, and the rate and the phase of its sway about each axis, in radians.
#[derive(Debug, Clone, Copy)]
struct Tremor {
    at: Vec3,
    radius: f32,
    angle: f32,
    passed: f32,
    lasts: f32,
    rates: Vec3,
    phases: Vec3,
}

/// The seed of the tremors' dice.
const SEED: u64 = 0x7472_656d_6f72;

impl ViewTremor {
    /// The most tremors that turn the view at once; one past them takes the oldest's place.
    const MOST: usize = 8;

    /// The seconds of a step, a frame of the original's.
    const STEP: f32 = 1.0 / 30.0;

    /// The share of its angle a tremor sways about each axis (`AXIS_ROTATION`, in radians).
    const SWAY: Vec3 = Vec3::new(
        7.5_f32.to_radians(),
        15.0_f32.to_radians(),
        5.0_f32.to_radians(),
    );

    /// The least and the most turns a second a sway starts at, and the turns a second it slows
    /// towards, all of it in its first second (`MIN_OMEGA`, `MAX_OMEGA`, `END_OMEGA`).
    const RATES: [f32; 2] = [12.5 * TAU, 15.0 * TAU];
    const LAST_RATE: f32 = TAU;

    /// The draws a step adds to each axis, one for each axis's sway.
    const DRAWS: usize = 3;

    /// Gives the view each shake and each tremor of the match's cues since the last frame.
    pub(crate) fn play(
        mut cues: NewCues<'_, '_>,
        rate: Res<'_, MatchRate>,
        (rig, heights): (Res<'_, CameraRig>, Option<Res<'_, GroundHeights>>),
        shake: Option<ResMut<'_, ViewShake>>,
        mut tremor: ResMut<'_, Self>,
    ) {
        let mut shake = shake;
        for cue in cues.read() {
            match cue {
                Cue::Shake { strength, at } => {
                    if let Some(shake) = &mut shake {
                        let pivot = rig.pivot();
                        let at = at.map_or(pivot, |at| Vec2::new(at.x.float(), at.z.float()));
                        shake
                            .bypass_change_detection()
                            .add(strength.float(), at, pivot);
                    }
                }
                Cue::Tremor(cue) => {
                    let [x, z] = [cue.at.x, cue.at.z].map(FloatNum::float);
                    let ground = (heights.as_deref()).map_or(0.0, |heights| heights.at(x, z));
                    let lasts = rate.lasts(cue.lasts).as_secs_f32();
                    tremor.add(&cue, Vec3::new(x, ground, z), lasts);
                }
                Cue::Sound { .. }
                | Cue::Speech(_)
                | Cue::StopSound(_)
                | Cue::StopSilenced
                | Cue::Mark { .. } => {}
            }
        }
    }

    /// Runs the steps the frame's time owes; a view of no tremor changes nothing.
    pub(crate) fn step(
        time: Res<'_, Time<ViewClock>>,
        (rig, heights): (Res<'_, CameraRig>, Option<Res<'_, GroundHeights>>),
        mut tremor: ResMut<'_, Self>,
    ) {
        if tremor.tremors.is_empty() && tremor.turn == Vec3::ZERO {
            return;
        }
        let pivot = rig.pivot();
        let ground = (heights.as_deref()).map_or(0.0, |heights| heights.at(pivot.x, pivot.y));
        let eye = rig.transform(ground).translation;
        for _ in 0..tremor.clock.take(time.delta_secs_f64(), Self::STEP) {
            tremor.turn_from(eye);
        }
    }

    /// Adds the tremor `cue` at `at`, over the ground, for `lasts` seconds.
    fn add(&mut self, cue: &CueTremor, at: Vec3, lasts: f32) {
        if self.tremors.len() == Self::MOST {
            self.tremors.remove(0);
        }
        let [least, most] = Self::RATES;
        let mut drawn =
            |least, most| Vec3::from_array([(); 3].map(|()| self.dice.between(least, most)));
        self.tremors.push(Tremor {
            at,
            radius: cue.radius.float(),
            angle: cue.degrees.float().to_radians(),
            passed: 0.0,
            lasts,
            rates: drawn(least, most),
            phases: drawn(0.0, TAU),
        });
    }

    /// A step of each tremor for a camera at `eye`: its turn the sum of theirs, each the sway of
    /// its angle and `DRAWS` draws of up to half of it either way, less the further the eye stands and the
    /// longer it lasted; one that lasted its time goes (`Compute_Rotations`).
    fn turn_from(&mut self, eye: Vec3) {
        self.turn = Vec3::ZERO;
        for tremor in &mut self.tremors {
            tremor.passed += Self::STEP;
            let near = 1.0 - eye.distance(tremor.at) / tremor.radius;
            let left = 1.0 - tremor.passed / tremor.lasts;
            if near <= 0.0 || left <= 0.0 {
                continue;
            }
            let angle = tremor.angle * near * left;
            let slowed = tremor.rates + (Self::LAST_RATE - tremor.rates) * tremor.passed;
            let sway = (slowed * tremor.passed + tremor.phases).map(f32::sin);
            let half = angle / 2.0;
            self.turn += Self::SWAY * sway * angle;
            for _ in 0..Self::DRAWS {
                let draws = [(); 3].map(|()| self.dice.between(-half, half));
                self.turn += Vec3::from_array(draws);
            }
        }
        self.tremors.retain(|tremor| tremor.passed < tremor.lasts);
    }

    /// The turn the tremors give the camera, in its own frame.
    pub(crate) fn rotation(&self) -> Quat {
        Quat::from_euler(EulerRot::XYZ, self.turn.x, self.turn.y, self.turn.z)
    }
}

impl Default for ViewTremor {
    fn default() -> Self {
        Self {
            tremors: Vec::new(),
            clock: StepClock::default(),
            turn: Vec3::ZERO,
            dice: ViewDice::new(SEED),
        }
    }
}

#[cfg(test)]
mod tests;
