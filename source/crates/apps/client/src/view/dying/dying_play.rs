use std::time::Duration;

use bevy::ecs::entity::Entity;
use campfire_client_files::{Collapse, DeathMotion, ModelSink, ToppleLook};

use crate::view::dying::topple_curve::ToppleCurve;
use crate::view::dying::{Collapsing, DyingDrawing, DyingMotion, Sinking, Toppling};
use crate::view::float_num::FloatNum;
use crate::view::view_dice::ViewDice;

/// How a type's dying look moves its drawing, as its look gives it in floats: a sink or a
/// collapse, each delay a range to draw from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum DyingPlay {
    Sink(SinkPlay),
    Collapse(CollapsePlay),
}

/// A sink's delay, its least and most seconds, and its rate in metres a second.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SinkPlay {
    delay: [f32; 2],
    rate: f32,
}

/// A collapse's delay, its least and most seconds, its gravity in metres a second squared, its
/// shudder in metres, and the seconds between its shudder's draws.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CollapsePlay {
    delay: [f32; 2],
    gravity: f32,
    shudder: f32,
    every: f32,
}

/// How a type's felled drawing falls, as its look gives it in floats: its speed and its
/// acceleration for each metre a second of its feller's speed, its bounce, its rest, the angle
/// it lies at, and its sink.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TopplePlay {
    velocity: f32,
    acceleration: f32,
    bounce: f32,
    rest: f32,
    angle: f32,
    sink: Option<SinkPlay>,
}

impl DyingPlay {
    pub(crate) fn of(look: &DeathMotion) -> Self {
        match *look {
            DeathMotion::Sink(sink) => Self::Sink(SinkPlay::of(sink)),
            DeathMotion::Collapse(Collapse {
                delay,
                gravity,
                shudder,
                every,
            }) => Self::Collapse(CollapsePlay {
                delay: delay.map(FloatNum::float),
                gravity: gravity.float(),
                shudder: shudder.float(),
                every: every.float(),
            }),
        }
    }

    /// The drawing `root`'s dying from `since`, each delay drawn by the dice of the root.
    pub(crate) fn start(self, root: Entity, since: Duration) -> DyingDrawing {
        let seed = root.to_bits();
        let mut dice = ViewDice::new(seed);
        let motion = match self {
            Self::Sink(sink) => DyingMotion::Sink(sink.start(&mut dice)),
            Self::Collapse(collapse) => DyingMotion::Collapse(Collapsing {
                delay: dice.between(collapse.delay[0], collapse.delay[1]),
                gravity: collapse.gravity,
                shudder: collapse.shudder,
                every: collapse.every,
                seed,
            }),
        };
        DyingDrawing { since, motion }
    }
}

impl SinkPlay {
    fn of(sink: ModelSink) -> Self {
        Self {
            delay: sink.delay.map(FloatNum::float),
            rate: sink.rate.float(),
        }
    }

    fn start(self, dice: &mut ViewDice) -> Sinking {
        Sinking {
            delay: dice.between(self.delay[0], self.delay[1]),
            rate: self.rate,
        }
    }
}

impl TopplePlay {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a share's billionths, at most 10⁹, round to the f32 nearest"
    )]
    pub(crate) fn of(look: &ToppleLook) -> Self {
        Self {
            velocity: look.velocity.float(),
            acceleration: look.acceleration.float(),
            bounce: look.bounce.parts() as f32 / 1e9,
            rest: look.rest.float(),
            angle: look.angle.float(),
            sink: look.sink.map(SinkPlay::of),
        }
    }

    /// The fall of the drawing `root` from `since`, felled by a unit at `speed` metres a second
    /// toward `yaw` radians about the vertical, its sink's delay drawn by the dice of the root.
    pub(crate) fn start(self, root: Entity, since: Duration, speed: f32, yaw: f32) -> DyingDrawing {
        let mut dice = ViewDice::new(root.to_bits());
        let curve = ToppleCurve {
            velocity: self.velocity * speed,
            acceleration: self.acceleration * speed,
            limit: self.angle,
            bounce: self.bounce,
            rest: self.rest,
        };
        let motion = DyingMotion::Topple(Toppling {
            curve,
            axis: Toppling::axis(yaw),
            sink: self.sink.map(|sink| sink.start(&mut dice)),
        });
        DyingDrawing { since, motion }
    }
}
