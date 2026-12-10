use bevy_ecs::query::{Added, Allow, Has};
use bevy_ecs::system::{Query, Res};
use campfire_host::{ClientFrame, JoinState, MatchEnded, UnitDied};
use campfire_log::LogEvent;
use campfire_mode::MatchEnd;
use campfire_net_sync::SyncedLocalTimeline;
use campfire_sim::{StableId, Unpredicted};
use campfire_units::{Avatar, Dead, Fallen, Owner};
use campfire_values::{TagSet, Team, UnitTags};

/// What a client logs of a frame and of the match it follows.
#[derive(Debug)]
pub(super) struct ClientReports;

/// The units whose death the server's state just brought, with their team, their owner, and
/// whether each is its owner's avatar.
type Died<'w, 's> = Query<
    'w,
    's,
    (
        &'static StableId,
        Option<&'static Team>,
        Option<&'static Owner>,
        Has<Avatar>,
        Option<&'static UnitTags>,
    ),
    (Added<Dead>, Allow<Unpredicted>),
>;

impl ClientReports {
    /// Logs the start of each frame in which the client plays, with the sim tick it predicts next.
    pub(super) fn frame(state: Res<'_, JoinState>, timeline: Option<SyncedLocalTimeline<'_, '_>>) {
        if let Some(tick) = state.sim_tick(timeline.as_ref().map(|timeline| timeline.tick())) {
            ClientFrame { tick }.log();
        }
    }

    /// Logs the end of the match, which reaches the client on the match's entity: its sim then
    /// predicts nothing more.
    pub(super) fn end(ended: Query<'_, '_, &MatchEnd, (Added<MatchEnd>, Allow<Unpredicted>)>) {
        for &end in &ended {
            MatchEnded::of(end).log();
        }
    }

    /// Logs each death the server's state brings, at the client's own tick, which runs ahead of the
    /// server's, once its timeline synced.
    pub(super) fn deaths(
        timeline: Option<SyncedLocalTimeline<'_, '_>>,
        state: Res<'_, JoinState>,
        died: Died<'_, '_>,
    ) {
        let tick = state.sim_tick(timeline.as_ref().map(|timeline| timeline.tick()));
        for (&id, team, owner, avatar, tags) in &died {
            let fallen = Fallen {
                id,
                team: team.copied(),
                owner: owner.map(|owner| owner.player_slot()),
                avatar,
                tags: tags.map_or(TagSet::NONE, |tags| tags.tags),
            };
            UnitDied::learned(tick, fallen).log();
        }
    }
}
