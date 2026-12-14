use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::system::{Res, ResMut};
use campfire_host::{JoinState, ReceivedTick, ShownAt, ShownTick};
use campfire_net_interpolation::InterpolationTimeline;
use campfire_net_replication::ConfirmedTickMap;
use campfire_sim::SimTick;

/// The server's tick a client follows: the one it received, the one a watcher's match stands at,
/// and the instant it draws the units it only receives at.
#[derive(Debug)]
pub(super) struct TickFollow;

impl TickFollow {
    /// Holds the sim tick the newest state the client received stands before, by the clock of the
    /// match it plays or watches.
    pub(super) fn received(
        state: Res<'_, JoinState>,
        confirmed: Res<'_, ConfirmedTickMap>,
        mut received: ResMut<'_, ReceivedTick>,
    ) {
        let clock = state.playing_clock().or_else(|| state.watching_clock());
        let tick = clock
            .zip(confirmed.newest_tick())
            .map(|(clock, last)| clock.next_after(last));
        received.set_if_neq(ReceivedTick::new(tick));
    }

    /// Holds the instant of the interpolation timeline by the clock of the match the client plays
    /// or watches, once the timeline synced (02-engine-core.md, A received unit is drawn on the
    /// interpolation timeline).
    pub(super) fn shown(
        state: Res<'_, JoinState>,
        timeline: Res<'_, InterpolationTimeline>,
        mut shown: ResMut<'_, ShownTick>,
    ) {
        let clock = state.playing_clock().or_else(|| state.watching_clock());
        let at = clock.filter(|_| timeline.is_synced()).map(|clock| {
            let now = timeline.now();
            ShownAt::new(clock.next_after(now.tick()), now.overstep().value())
        });
        shown.set_if_neq(ShownTick::new(at));
    }

    /// Holds a watching client's sim tick at the state the server sent it last, as a playing
    /// client's runs with its timeline, so what reads the tick, a report and the HUD's clock, stands
    /// at what the client draws.
    pub(super) fn watched(
        state: Res<'_, JoinState>,
        received: Res<'_, ReceivedTick>,
        mut tick: ResMut<'_, SimTick>,
    ) {
        let (Some(_), Some(next)) = (state.watching_clock(), received.get()) else {
            return;
        };
        if tick.start() != next {
            *tick = SimTick::new(next);
        }
    }
}
