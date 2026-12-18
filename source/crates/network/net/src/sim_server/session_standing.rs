use bevy_ecs::change_detection::{DetectChanges, DetectChangesMut};
use bevy_ecs::lifecycle::RemovedComponents;
use bevy_ecs::query::Changed;
use bevy_ecs::resource::Resource;
use bevy_ecs::system::{Local, NonSend, Query, Res, ResMut, SystemParam};
use campfire_common::PlayerSlot;
use campfire_host::{BotDriver, ServerBots};
use campfire_protocol::{
    Control, Delegation, ListedSlot, ListingPhase, PlayerSlotPlan, SessionLog, SlotHolder,
};
use campfire_runner::Session;

use crate::sim_server::lobby::Lobby;
use crate::sim_server::seat::{LobbySeat, Seat};
use crate::sim_server::server_session::ServerSession;

/// Where the server's session stands for a player who looks for one, as its listing says: its
/// phase, the player slots of its lobby no player took, and who holds the others, which its
/// change marks for a lister to sign again (05-protocol-spec.md, A listing carries a join;
/// 05-protocol-spec.md, A listing expires; 05-protocol-spec.md, A listing names its players).
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct SessionStanding {
    pub phase: ListingPhase,
    /// At most the session's player slots, none once its match started.
    pub open: u16,
    /// The player slots a player or a bot holds, in order: in the lobby, the players seated in
    /// the order of their places and the plan's bots; in the match, each slot's controller.
    pub roster: Vec<ListedSlot>,
}

/// What the standing follows: the session, its log once its match runs, the bots that drive it,
/// the links' seats, and whether a seat changed or went.
#[derive(SystemParam)]
pub(crate) struct StandingSources<'w, 's> {
    session: Res<'w, ServerSession>,
    log: Option<Res<'w, Session>>,
    driver: Option<NonSend<'w, BotDriver>>,
    seats: Query<'w, 's, &'static Seat>,
    seated: Query<'w, 's, (), Changed<Seat>>,
    unseated: RemovedComponents<'w, 's, Seat>,
}

impl SessionStanding {
    /// Where a session stands before it opens: waiting, open to no one yet, and held by no one.
    pub(crate) const OPENING: Self = Self {
        phase: ListingPhase::Waiting,
        open: 0,
        roster: Vec::new(),
    };

    /// Follows the session of `sources` and, in its lobby, the players its seats hold, or, in its
    /// match, its log's controllers, of which `followed` counts the changes it read: changed only
    /// when the standing is, and worked out only when the session, a seat or a controller
    /// changed.
    pub(crate) fn follow(
        mut sources: StandingSources<'_, '_>,
        mut standing: ResMut<'_, Self>,
        mut followed: Local<'_, usize>,
    ) {
        let changes = (sources.log.as_ref()).map_or(0, |session| session.log().changes().len());
        let unseated = sources.unseated.read().count() > 0;
        let due = sources.session.is_changed()
            || !sources.seated.is_empty()
            || unseated
            || changes != *followed;
        if !due {
            return;
        }
        *followed = changes;
        let now = match &*sources.session {
            ServerSession::Opening => Self::OPENING,
            ServerSession::Lobby(lobby) => Self::of_lobby(lobby, &sources.seats),
            ServerSession::Restoring(_)
            | ServerSession::ReplayWaiting(_)
            | ServerSession::Live(_)
            | ServerSession::Replay(_) => Self {
                phase: ListingPhase::Playing,
                open: 0,
                roster: (sources.log.as_ref()).map_or_else(Vec::new, |session| {
                    Self::of_log(
                        session.log(),
                        sources.driver.as_deref().map(BotDriver::bots),
                    )
                }),
            },
            ServerSession::Ended => Self {
                phase: ListingPhase::Ended,
                open: 0,
                roster: Vec::new(),
            },
        };
        standing.set_if_neq(now);
    }

    /// The standing of `lobby`, whose players `seats` hold: its plan's player slots of a player
    /// taken in the order of the players' places, the others open, and its bots.
    fn of_lobby(lobby: &Lobby, seats: &Query<'_, '_, &Seat>) -> Self {
        let mut joined: Vec<(u64, &Delegation)> = (seats.iter())
            .filter_map(|seat| match seat {
                Seat::Lobby(LobbySeat::Player { delegation, place }) => {
                    Some((*place, &**delegation))
                }
                _ => None,
            })
            .collect();
        joined.sort_unstable_by_key(|&(place, _)| place);
        let open = (lobby.players().checked_sub(joined.len()))
            .expect("a lobby seats no more players than its player slots");
        let mut joined = joined.into_iter();
        let mut roster = Vec::new();
        for (at, plan) in lobby.terms().player_slots.iter().enumerate() {
            let player_slot = PlayerSlot::new(u32::try_from(at).expect("player slots fit 32 bits"));
            let holder = match plan {
                PlayerSlotPlan::Player => match joined.next() {
                    Some((_, delegation)) => Self::player(delegation),
                    None => continue,
                },
                PlayerSlotPlan::Bot => SlotHolder::Bot {
                    name: lobby.bots().name_of(player_slot).cloned(),
                },
                PlayerSlotPlan::Open => continue,
            };
            roster.push(Self::listed(player_slot, holder));
        }
        Self {
            phase: ListingPhase::Waiting,
            open: u16::try_from(open).expect("a session's player slots fit 16 bits"),
            roster,
        }
    }

    /// Who controls each player slot of `log`, a bot's name as `bots`, the server's, give it.
    pub(super) fn of_log(log: &SessionLog, bots: Option<&ServerBots>) -> Vec<ListedSlot> {
        let mut roster = Vec::new();
        for player_slot in (0..log.player_slot_count()).map(PlayerSlot::new) {
            let holder = match log.controller(player_slot) {
                Some(Control::Player { delegation, .. }) => Self::player(delegation),
                Some(Control::Bot) => SlotHolder::Bot {
                    name: bots.and_then(|bots| bots.name_of(player_slot).cloned()),
                },
                Some(Control::Open | Control::Reserved) | None => continue,
            };
            roster.push(Self::listed(player_slot, holder));
        }
        roster
    }

    /// The player of `delegation`, by their main key and the name they joined with.
    fn player(delegation: &Delegation) -> SlotHolder {
        SlotHolder::Player {
            main: *delegation.main_key(),
            name: delegation.terms().name.clone(),
        }
    }

    fn listed(player_slot: PlayerSlot, holder: SlotHolder) -> ListedSlot {
        ListedSlot {
            player_slot: u16::try_from(player_slot.index()).expect("player slots fit 16 bits"),
            holder,
        }
    }
}
