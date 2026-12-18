use std::f32::consts::{PI, TAU};
use std::time::Duration;

use bevy::ecs::component::Component;
use bevy::ecs::system::{Res, SystemParam};
use bevy::math::Vec3;
use bevy::time::{Fixed, Time};
use campfire_common::Tick;
use campfire_host::{ReceivedTick, ShownAt, ShownTick};

use crate::view::glide::state_track::{StateStop, StateTrack};
use crate::view::view_clock::ViewClock;

pub(crate) mod state_track;

/// Where a drawing's root stands on the ground and the way it turns, between two of its unit's.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) enum Glide {
    /// A unit the client predicts, which moves in each tick the client runs: its spot after the
    /// tick before last and after the last tick. It is drawn one tick late, between the two, by the
    /// share of the next tick that passed, as the network stack's frame interpolation draws: exact
    /// at any speed, at a pause, and after a rollback, which runs the ticks again.
    Ticked { before: Spot, last: Spot },
    /// A unit the client only receives: the spots its states gave it, drawn at the instant the
    /// client shows received units at, between the two about it (02-engine-core.md, A received
    /// unit is drawn on the interpolation timeline).
    Received(StateTrack),
}

/// What a unit's drawing follows: the ticks the client runs, for a unit it predicts, or the
/// states the client receives, for one it only receives, the newest of the tick it stands before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Follows {
    Ticks,
    Receipts(Tick),
}

/// A drawing's place and the way it turns about the vertical, in radians.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Spot {
    pub(crate) point: Vec3,
    pub(crate) yaw: f32,
}

/// The clocks a frame is drawn at: how long a tick lasts by the match's clock, the share of the
/// next tick that passed, and the instant received units are shown at, none before the client's
/// timeline syncs.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FrameClock {
    pub(crate) timestep: Duration,
    pub(crate) fraction: f32,
    pub(crate) shown: Option<ShownAt>,
}

/// The clocks a system reads to draw a frame: the match's clock, the fixed clock and the instant
/// received units are shown at.
#[derive(SystemParam, Debug)]
pub(crate) struct FrameClocks<'w> {
    clock: Res<'w, Time<ViewClock>>,
    fixed: Res<'w, Time<Fixed>>,
    shown: Res<'w, ShownTick>,
}

impl FrameClocks<'_> {
    /// The frame's clock.
    pub(crate) fn get(&self) -> FrameClock {
        FrameClock {
            timestep: self.clock.context().timestep(),
            fraction: self.fixed.overstep_fraction(),
            shown: self.shown.get(),
        }
    }
}

impl Follows {
    /// What a drawing follows of a unit the client only receives, if `received`, whose newest
    /// state stands before `newest`; none of a received unit before the client holds a state of
    /// its match, which is drawn once it does.
    pub(crate) fn of(received: bool, newest: ReceivedTick) -> Option<Self> {
        if received {
            newest.get().map(Self::Receipts)
        } else {
            Some(Self::Ticks)
        }
    }
}

impl Spot {
    /// The spot `share` of the way from it to `to`: the place along the line, the yaw the
    /// shorter way round.
    pub(crate) fn lerp(self, to: Self, share: f32) -> Self {
        let turn = (to.yaw - self.yaw + PI).rem_euclid(TAU) - PI;
        Self {
            point: self.point.lerp(to.point, share),
            yaw: self.yaw + turn * share,
        }
    }
}

impl Glide {
    /// A drawing at rest at `spot` that follows `follows`.
    pub(crate) const fn rest(spot: Spot, follows: Follows) -> Self {
        match follows {
            Follows::Ticks => Self::ticked(spot),
            Follows::Receipts(tick) => Self::Received(StateTrack::new(StateStop { tick, spot })),
        }
    }

    /// A received unit's drawing that takes over a drawing standing at `from` on `clock`, whose
    /// first state is `stop`: it glides from there to the state on the timeline, as a stand-in
    /// hands its place to its projectile (02-engine-core.md, A predicted shot draws a stand-in).
    pub(crate) fn handed(from: Spot, stop: StateStop, clock: FrameClock) -> Self {
        let mut track = StateTrack::new(stop);
        if let Some(shown) = clock.shown.filter(|shown| shown.tick() < stop.tick) {
            track = StateTrack::new(StateStop {
                tick: shown.tick(),
                spot: from,
            });
            track.receive(stop, None, clock.shown);
        }
        Self::Received(track)
    }

    /// A predicted unit's drawing at rest at `spot`.
    pub(crate) const fn ticked(spot: Spot) -> Self {
        Self::Ticked {
            before: spot,
            last: spot,
        }
    }

    /// Takes the predicted unit's spot after a tick. A drawing that followed a received unit
    /// starts at `spot`, as the unit became predicted.
    pub(crate) const fn tick(&mut self, spot: Spot) {
        *self = match *self {
            Self::Ticked { last, .. } => Self::Ticked {
                before: last,
                last: spot,
            },
            Self::Received(_) => Self::ticked(spot),
        };
    }

    /// Takes the received unit's new state `stop`, which held its last spot through the client's
    /// newest state before, `held`, and forgets the stops `clock` shows no more. A drawing that
    /// followed a predicted unit stands where it is drawn on `clock` until `held`, as the unit
    /// became received.
    pub(crate) fn receive(&mut self, stop: StateStop, held: Option<Tick>, clock: FrameClock) {
        if matches!(self, Self::Ticked { .. }) {
            *self = Self::Received(StateTrack::new(StateStop {
                tick: held.unwrap_or(stop.tick),
                spot: self.at(clock),
            }));
        }
        if let Self::Received(track) = self {
            track.receive(stop, held, clock.shown);
        }
    }

    /// Whether a received unit's drawing has still to reach a stop ahead of what `clock` shows.
    pub(crate) fn ends_after(&self, clock: FrameClock) -> bool {
        match self {
            Self::Ticked { .. } => false,
            Self::Received(track) => track.ends_after(clock.shown),
        }
    }

    /// The meters a second of the match its drawing walks on `clock`, as
    /// `PhysicsBehavior::getVelocityMagnitude` gives a unit's: its velocity's length.
    pub(crate) fn speed(&self, clock: FrameClock) -> f32 {
        self.velocity(clock).length()
    }

    /// The velocity its drawing moves at on `clock`, in meters a second of the match: a predicted
    /// unit's step of its last tick; a received unit's step between the two states it is drawn
    /// between, none before its first and past its last.
    pub(crate) fn velocity(&self, clock: FrameClock) -> Vec3 {
        if clock.timestep.is_zero() {
            return Vec3::ZERO;
        }
        match self {
            Self::Ticked { before, last } => {
                (last.point - before.point) / clock.timestep.as_secs_f32()
            }
            Self::Received(track) => track.velocity(clock.shown, clock.timestep),
        }
    }

    /// Where it stands on `clock`.
    pub(crate) fn at(&self, clock: FrameClock) -> Spot {
        match self {
            Self::Ticked { before, last } => before.lerp(*last, clock.fraction.clamp(0.0, 1.0)),
            Self::Received(track) => track.at(clock.shown),
        }
    }
}

#[cfg(test)]
mod tests;
