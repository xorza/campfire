use std::time::Duration;

use bevy::math::Vec3;
use campfire_common::Tick;
use campfire_host::ShownAt;

use crate::view::float_num::FloatNum;
use crate::view::glide::Spot;

/// The most stops a track holds: the interpolation delay spans two send intervals and the
/// link's jitter, a few states of a unit that moves in each; past it the oldest goes, and the
/// drawing skips to the next.
const STOPS: usize = 8;

/// A spot a received state gave its unit, at the sim tick the state stands before.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct StateStop {
    pub(crate) tick: Tick,
    pub(crate) spot: Spot,
}

/// The stops of a received unit's drawing, oldest first, each of a later tick than the one
/// before: the last at or before the instant shown, and those after it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct StateTrack {
    stops: [StateStop; STOPS],
    count: usize,
}

/// The two stops about an instant, and the share of the way from the first to the second.
#[derive(Debug, Clone, Copy)]
struct Bracket {
    from: StateStop,
    to: StateStop,
    share: f32,
}

impl StateTrack {
    /// A track of the one stop `stop`.
    pub(crate) const fn new(stop: StateStop) -> Self {
        Self {
            stops: [stop; STOPS],
            count: 1,
        }
    }

    /// Takes the unit's new state `stop`, which held its last spot through `held`, the client's
    /// newest state before: a stop there first, so the drawing stands until then and moves
    /// only over the ticks the unit moved in. A stop of the tick of the last replaces it. Then
    /// forgets the stops before the last one at or before `shown`.
    pub(crate) fn receive(&mut self, stop: StateStop, held: Option<Tick>, shown: Option<ShownAt>) {
        let last = self.last();
        if stop.tick <= last.tick {
            self.stops[self.count - 1].spot = stop.spot;
            return;
        }
        if let Some(held) = held.filter(|&held| held > last.tick && held < stop.tick) {
            self.push(StateStop {
                tick: held,
                spot: last.spot,
            });
        }
        self.push(stop);
        if let Some(shown) = shown {
            let passed = self.stops[1..self.count]
                .iter()
                .take_while(|later| later.tick <= shown.tick())
                .count();
            self.drop_oldest(passed);
        }
    }

    /// Whether a stop lies ahead of `shown`, which the drawing has still to reach.
    pub(crate) fn ends_after(&self, shown: Option<ShownAt>) -> bool {
        shown.is_some_and(|shown| self.last().tick > shown.tick())
    }

    /// Where it stands at `shown`: between the two stops about it, at the first before every
    /// stop and at the last after every one, or before the client's timeline syncs.
    pub(crate) fn at(&self, shown: Option<ShownAt>) -> Spot {
        match self.bracket(shown) {
            Ok(bracket) => bracket.from.spot.lerp(bracket.to.spot, bracket.share),
            Err(stop) => stop.spot,
        }
    }

    /// The velocity it moves at at `shown`, in meters a second at ticks of `timestep`: the step
    /// between the two stops about it over the ticks between them; none where it stands at one.
    pub(crate) fn velocity(&self, shown: Option<ShownAt>, timestep: Duration) -> Vec3 {
        let Ok(Bracket { from, to, .. }) = self.bracket(shown) else {
            return Vec3::ZERO;
        };
        let ticks = Self::ticks(from.tick, to.tick);
        (to.spot.point - from.spot.point) / (ticks * timestep.as_secs_f32())
    }

    /// The two stops about `shown`, or the one it stands at.
    fn bracket(&self, shown: Option<ShownAt>) -> Result<Bracket, StateStop> {
        let stops = &self.stops[..self.count];
        let Some(shown) = shown else {
            return Err(self.last());
        };
        let next = stops.partition_point(|stop| stop.tick <= shown.tick());
        if next == 0 {
            return Err(stops[0]);
        }
        let Some(&to) = stops.get(next) else {
            return Err(self.last());
        };
        let from = stops[next - 1];
        let into = Self::ticks(from.tick, shown.tick()) + shown.share().float();
        Ok(Bracket {
            from,
            to,
            share: into / Self::ticks(from.tick, to.tick),
        })
    }

    /// The ticks from `from` to the later `to`, as a drawing's share takes them.
    const fn ticks(from: Tick, to: Tick) -> f32 {
        let ticks = to.since(from).expect("a later tick").get();
        #[expect(
            clippy::cast_precision_loss,
            reason = "a share of the ticks between two states needs no more than an f32's 24 bits"
        )]
        let ticks = ticks as f32;
        ticks
    }

    const fn last(&self) -> StateStop {
        self.stops[self.count - 1]
    }

    /// Adds `stop` after the last, the oldest going when the track is full.
    fn push(&mut self, stop: StateStop) {
        if self.count == STOPS {
            self.drop_oldest(1);
        }
        self.stops[self.count] = stop;
        self.count += 1;
    }

    /// Forgets the oldest `count` stops, keeping the last.
    fn drop_oldest(&mut self, count: usize) {
        debug_assert!(count < self.count, "a track keeps its last stop");
        self.stops.copy_within(count..self.count, 0);
        self.count -= count;
    }
}
