use serde::{Deserialize, Serialize};

/// How a chassis rides, in the units of the effects file's step
/// (12-client.md, A chassis rides by its effects file's numbers): the share of two bodies' radii
/// within which a chassis on treads rides over the other, how rough that ride is, a tilt of `rough` for each metre a step squared the
/// chassis moves, at most `rough_most` each way, the share of the reach past which it rides the
/// other's top, below it a ramp whose way rises `ramp_rise` for each metre along it, the radians
/// a step its pitch's rate gains as it leaves a unit it was lifted over, the metres a step
/// squared its lift falls by, the least climb in metres a step the air's pitch follows, the share
/// of a suspended wheel's offset its pitch and roll lower, and the share of the way to its steer
/// a front wheel turns a step.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RidePhysics {
    pub overlap_share: f32,
    pub rough: f32,
    pub rough_most: f32,
    pub ramp_end: f32,
    pub ramp_rise: f32,
    pub leave_kick: f32,
    pub lift_fall: f32,
    pub still_climb: f32,
    pub wheel_spring: f32,
    pub wheel_steer: f32,
}

impl RidePhysics {
    /// A chassis rides over no unit, its lift never falls, the air's pitch follows any climb, and
    /// a suspension's wheels neither lower nor steer.
    pub const NONE: Self = Self {
        overlap_share: 0.0,
        rough: 0.0,
        rough_most: 0.0,
        ramp_end: 0.0,
        ramp_rise: 0.0,
        leave_kick: 0.0,
        lift_fall: 0.0,
        still_climb: 0.0,
        wheel_spring: 0.0,
        wheel_steer: 0.0,
    };

    /// Whether it holds: shares of 0 to 1, a roughness, a fall and a least climb of none below 0,
    /// each finite.
    pub fn holds(&self) -> bool {
        let share = |share: f32| (0.0..=1.0).contains(&share);
        let size = |size: f32| size >= 0.0 && size.is_finite();
        share(self.overlap_share)
            && size(self.rough)
            && size(self.rough_most)
            && share(self.ramp_end)
            && self.ramp_rise.is_finite()
            && self.leave_kick.is_finite()
            && size(self.lift_fall)
            && size(self.still_climb)
            && share(self.wheel_spring)
            && share(self.wheel_steer)
    }

    pub fn is_none(&self) -> bool {
        *self == Self::NONE
    }
}
