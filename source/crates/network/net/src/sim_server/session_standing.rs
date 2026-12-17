use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::resource::Resource;
use bevy_ecs::system::{Query, Res, ResMut};
use campfire_protocol::ListingPhase;

use crate::sim_server::seat::{LobbySeat, Seat};
use crate::sim_server::server_session::ServerSession;

/// Where the server's session stands for a player who looks for one, as its listing says: its
/// phase, and the player slots of its lobby no player took, which its change marks for a lister
/// to sign again (05-protocol-spec.md, A listing carries a join; 05-protocol-spec.md, A listing expires).
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionStanding {
    pub phase: ListingPhase,
    /// At most the session's player slots, none once its match started.
    pub open: u16,
}

impl SessionStanding {
    /// Where a session stands before it opens: waiting, and open to no one yet.
    pub(crate) const OPENING: Self = Self {
        phase: ListingPhase::Waiting,
        open: 0,
    };

    /// Follows `session` and, in its lobby, the players `seats` hold: changed only when the
    /// standing is.
    pub(crate) fn follow(
        session: Res<'_, ServerSession>,
        seats: Query<'_, '_, &Seat>,
        mut standing: ResMut<'_, Self>,
    ) {
        let now = match &*session {
            ServerSession::Opening => Self::OPENING,
            ServerSession::Lobby(lobby) => {
                let joined = (seats.iter())
                    .filter(|seat| matches!(seat, Seat::Lobby(LobbySeat::Player { .. })))
                    .count();
                let open = (lobby.players().checked_sub(joined))
                    .expect("a lobby seats no more players than its player slots");
                Self {
                    phase: ListingPhase::Waiting,
                    open: u16::try_from(open).expect("a session's player slots fit 16 bits"),
                }
            }
            ServerSession::Restoring(_)
            | ServerSession::ReplayWaiting(_)
            | ServerSession::Live(_)
            | ServerSession::Replay(_) => Self {
                phase: ListingPhase::Playing,
                open: 0,
            },
            ServerSession::Ended => Self {
                phase: ListingPhase::Ended,
                open: 0,
            },
        };
        standing.set_if_neq(now);
    }
}
