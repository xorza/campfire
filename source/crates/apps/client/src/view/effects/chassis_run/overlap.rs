use std::f32::consts::PI;

use bevy::math::Vec3;
use campfire_client_files::Ridden;

use crate::view::float_num::FloatNum;
use crate::view::view_dice::ViewDice;

/// The unit a drawing's crusher drives over, as its chassis on treads rides it: the way to its
/// center on the ground plane from the crusher's, in metres, the two bodies' radii together, and
/// how it is ridden (02-engine-core.md, A tread rides over what it drives over).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Overlap {
    pub(crate) toward: Vec3,
    pub(crate) radii: f32,
    pub(crate) ridden: RiddenOver,
}

/// How a chassis rides a unit it overlaps: up a ramp to its body's height and then on its top,
/// or on a flat height however near, each in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum RiddenOver {
    Ramp(f32),
    Flat(f32),
}

/// A look's `Ridden` in floats.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum RiddenPlay {
    Over,
    Flat(f32),
}

/// What a chassis rides this step over the unit it overlaps: the ground's normal in place of the
/// terrain's, and the lift it rises to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct OverRide {
    pub(super) normal: Vec3,
    pub(super) lift: f32,
}

/// A chassis's lift off the ground over what it rides, in metres, its rate, in metres a step,
/// and whether it overlapped a unit the step before, as `DrawableLocoInfo` keeps `m_overlapZ`
/// and `m_overlapZVel` and the physics its previous overlap.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Lift {
    pub(super) height: f32,
    pub(super) rate: f32,
    pub(super) overlapped: bool,
}

impl RiddenPlay {
    pub(crate) fn of(ridden: Ridden) -> Self {
        match ridden {
            Ridden::Over => Self::Over,
            Ridden::Flat(height) => Self::Flat(height.float()),
        }
    }

    /// How a unit of a body `height` metres tall is ridden.
    pub(crate) const fn over(self, height: f32) -> RiddenOver {
        match self {
            Self::Over => RiddenOver::Ramp(height),
            Self::Flat(flat) => RiddenOver::Flat(flat),
        }
    }
}

impl Overlap {
    /// What a chassis rides over it, moving `moved` metres on the ground plane a step, as
    /// `calcPhysicsXformTreads` rides its overlap: none past 0.8 of the radii, its centers'
    /// reach; within it, by its share of the reach the centers lie in, a ramp below half of it up
    /// twice that share of the height, its normal across the way to its center raised by 0.2
    /// under an up shaken by `rough` each way of `dice`, and from half of it, or ridden flat, its
    /// top, the normal up shaken alike; `rough` 5 times the step's move squared, at most 0.5.
    pub(super) fn ride(self, moved: f32, dice: &mut ViewDice) -> Option<OverRide> {
        // `OVERLAP_SHRINK_FACTOR`, the share of the radii two centers ride within, and
        // `OVERLAP_ROUGH_VIBRATION_FACTOR` and `MAX_ROUGH_VIBRATION`.
        const SHRINK: f32 = 0.8;
        const ROUGH: f32 = 5.0;
        const ROUGH_MOST: f32 = 0.5;
        // The share of the reach a ramp ends at, as Zero Hour tests it against its flat height.
        const RAMP_END: f32 = 0.5;
        // The rise of the way along a ramp, as `calcPhysicsXformTreads` raises it.
        const RAMP_RISE: f32 = 0.2;
        let reach = SHRINK * self.radii;
        let distance = self.toward.length();
        if distance >= reach {
            return None;
        }
        let share = (1.0 - distance / reach).clamp(0.0, 1.0);
        let rough = (ROUGH * moved * moved).min(ROUGH_MOST);
        let mut shaken = || {
            let x = dice.between(-rough, rough);
            let z = dice.between(-rough, rough);
            Vec3::new(x, 1.0, z).normalize()
        };
        let ride = match self.ridden {
            RiddenOver::Ramp(height) if share < RAMP_END => {
                let way = Vec3::new(
                    self.toward.x / distance,
                    RAMP_RISE,
                    self.toward.z / distance,
                );
                let across = way.cross(shaken());
                OverRide {
                    normal: across.cross(way).normalize(),
                    lift: height * 2.0 * share,
                }
            }
            RiddenOver::Ramp(height) | RiddenOver::Flat(height) => OverRide {
                normal: shaken(),
                lift: height,
            },
        };
        Some(ride)
    }
}

impl Lift {
    /// The pitch's rate a chassis gains as it leaves a unit it was lifted over,
    /// `LEAVE_OVERLAP_PITCH_KICK`.
    pub(super) const LEAVE_KICK: f32 = PI / 128.0;

    /// Rises to `lift` when it passes its height, at rest, and gives the height its chassis is
    /// drawn at, half its own; then falls by its rate, which gravity lowers by 0.2 a step, to the
    /// ground, as `calcPhysicsXformTreads` moves its `m_overlapZ`.
    pub(super) fn rise(&mut self, lift: f32) -> f32 {
        // The lift's fall a step squared, Zero Hour's fake gravity.
        const FALL: f32 = 0.2;
        if lift > self.height {
            self.height = lift;
            self.rate = 0.0;
        }
        let drawn = self.height / 2.0;
        if self.height > 0.0 {
            self.rate -= FALL;
            self.height += self.rate;
        }
        if self.height <= 0.0 {
            self.height = 0.0;
            self.rate = 0.0;
        }
        drawn
    }
}
