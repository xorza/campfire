use bevy_ecs::prelude::*;
use bevy_ecs::system::SystemParam;
use bevy_time::{Fixed, Time};
use campfire_net_connection::{Client, Connected, NetworkTopology, NetworkingState};
use campfire_net_core::NetTick;
use campfire_net_sync::{InputTimelineSetup, RemoteTimeline, SyncedLocalTimeline, TimelineHold};

use crate::prediction_counts::PredictionCounts;

/// The client's hold at its rollback window's edge: it runs no fixed tick that would take it more
/// than its window past the newest tick of its server's packets, as no rollback could reach the
/// state a server that stalled sends next, as GGPO stops at its prediction barrier
/// (11-net-stack/time.md, A client predicts no further than its rollback window). A frame's fixed
/// loop stops at the edge, its time left discarded, and the frames after it run no tick, as the
/// sync stands the virtual time, until a packet takes the edge further.
#[derive(Debug)]
pub(crate) struct PredictionHold;

/// What the hold reads of the client: its link's newest packet, and its window.
#[derive(SystemParam)]
pub(crate) struct HoldInputs<'w, 's> {
    networking: Res<'w, NetworkingState>,
    timeline: SyncedLocalTimeline<'w, 's>,
    input_setup: Res<'w, InputTimelineSetup>,
    remotes: Query<'w, 's, &'static RemoteTimeline, (With<Client>, With<Connected>)>,
}

impl HoldInputs<'_, '_> {
    /// Whether the client's tick stands at its window past its server's newest packet; never
    /// before a packet came.
    fn at_edge(&self) -> bool {
        let NetworkTopology::Client(client) = self.networking.topology else {
            return false;
        };
        let newest: Option<NetTick> =
            (self.remotes.get(client).ok()).and_then(RemoteTimeline::last_received_tick);
        newest.is_some_and(|newest| {
            self.timeline.tick() - newest >= i32::from(self.input_setup.max_predicted_ticks())
        })
    }
}

impl PredictionHold {
    /// Ends the frame's fixed loop after a tick that reached the edge: the time left of the
    /// frame is discarded, so the client resumes at its pace instead of in a burst.
    pub(crate) fn stop_loop(inputs: HoldInputs<'_, '_>, mut fixed: ResMut<'_, Time<Fixed>>) {
        if inputs.at_edge() {
            let left = fixed.overstep();
            fixed.discard_overstep(left);
        }
    }

    /// Holds the timeline for the next frame while the client stands at the edge, and counts
    /// each frame it holds.
    pub(crate) fn hold(
        inputs: HoldInputs<'_, '_>,
        mut hold: ResMut<'_, TimelineHold>,
        mut counts: ResMut<'_, PredictionCounts>,
    ) {
        let next = if inputs.at_edge() {
            counts.held_frames += 1;
            TimelineHold::Held
        } else {
            TimelineHold::Runs
        };
        hold.set_if_neq(next);
    }
}

#[cfg(test)]
mod tests;
