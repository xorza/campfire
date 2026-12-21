use std::num::NonZeroU32;
use std::sync::Arc;

use bevy_ecs::entity::Entity;
use bevy_ecs::system::EntityCommand;
use bevy_ecs::world::World;
use campfire_common::PlayerSlot;
use campfire_host::Dismissed;
use campfire_host::JoinError;
use campfire_host::ServerBots;
use campfire_host::ServerDir;
use campfire_host::ServerSetup;
use campfire_host::{SessionDir, SessionFiles};
use campfire_mode::{
    HostPicks, OptionPicks, OptionValue, PlayerSlotPick, PlayerSlotPicks, SlotTeams, TeamPick,
};
use campfire_package::ModePackages;
use campfire_protocol::{
    Delegation, InputRules, PlayerSlotPlan, PlayerSlotStart, SeedChain, SegmentCount, ServerSeeds,
    SessionHeader, SessionLog, SessionPrivate, SessionTerms,
};
use campfire_runner::{CheckedTerms, HostChoices, OfferedTerms, SessionRules, TermsError};
use campfire_values::TeamSet;
use campfire_visibility::HostVisibility;
use tracing::info;

use crate::sim_server::lobby::error::{KeepFilesError, LobbyError, LobbyOpenError};
use crate::sim_server::offering::Offering;
use crate::sim_server::seat::{LobbySeat, Seat};
use crate::sim_server::spectators::Spectators;

pub(crate) mod error;

/// A session open for players to join: the server offers each connected client the terms and a
/// challenge, checks each answer, gives the players player slots in the order they joined, those of
/// one frame in `Offering::check_all`'s order, and starts the match when every player slot is
/// taken. A main key that joined again takes its place back, and its older link ends. Who joined
/// is each link's seat, and no record of the lobby's.
#[derive(Debug)]
pub struct Lobby {
    offering: Offering,
    seed_chain: SeedChain,
    packages: Arc<ModePackages>,
    /// How many player slots players take: every player slot but the bots'.
    players: usize,
    /// Whom it waits for before its match starts.
    start: LobbyStart,
    bots: ServerBots,
    server: ServerSetup,
    /// The session's terms as the mode's rules made them: its visibility, which bounds its
    /// spectators, and its picks.
    checked: CheckedTerms,
    /// Where the session's log and snapshots go as the server writes them, once it keeps them.
    files: Option<SessionFiles>,
}

/// What a server opens a new session of its own with, which `Lobby::open` makes the rest of.
#[derive(Debug)]
pub struct LobbyOpening {
    pub packages: Arc<ModePackages>,
    /// The bots the server plays: their player slots are the bots'.
    pub bots: ServerBots,
    /// The player slots no one takes at the start, which a late join may take; the rest but the
    /// bots' are the players'.
    pub open: Vec<PlayerSlot>,
    /// What the host sets of the session's visibility, within what the mode leaves it.
    pub host: HostVisibility,
    /// The values the host picks of the mode's options, the others their defaults.
    pub options: Vec<OptionValue>,
    /// The values the host picks of each player slot's choices of values, the others none.
    pub player_slot_picks: Vec<PlayerSlotPick>,
    /// The teams the host picks of player slots, the others filling the teams in order.
    pub teams: Vec<TeamPick>,
    pub server: ServerSetup,
    pub start: LobbyStart,
}

/// Whom a lobby waits for before its match starts: every player slot taken, of a plan of one
/// player slot at least; or, of a local watch, also its watcher, the client that hosts it, of a
/// plan that may hold bots alone (08-sessions.md, A local session may hold bots alone).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LobbyStart {
    Players,
    Watched,
}

/// What a server opens a session with: its opening, and the session's rules a new session of
/// its own takes from the mode and the server's entropy.
#[derive(Debug)]
pub struct LobbySetup {
    pub opening: LobbyOpening,
    pub seed_chain: SeedChain,
    /// Ticks a second, which the mode's range must hold.
    pub tick_hz: NonZeroU32,
    pub inputs: InputRules,
    /// How many player slots the session plays.
    pub player_slots: usize,
}

/// What a lobby that starts gives its match: the log of its header, with each joined player in
/// their player slot, the seeds of its segments, its files when the server keeps them, each
/// player's link with its player slot, and what the lobby opened with.
#[derive(Debug)]
pub(crate) struct StartedLobby {
    pub(crate) log: SessionLog,
    pub(crate) seeds: ServerSeeds,
    pub(crate) files: Option<SessionFiles>,
    pub(crate) clients: Vec<(PlayerSlot, Entity)>,
    pub(crate) packages: Arc<ModePackages>,
    pub(crate) server: ServerSetup,
    pub(crate) bots: ServerBots,
    pub(crate) checked: CheckedTerms,
}

impl Lobby {
    /// A new session of a server, as `new` opens it, its files kept under `data`: every player_slot
    /// the mode has, its seed chain fresh from the server's entropy, at the mode's default rate,
    /// its inputs within `InputRules::LAN`. An error when it does not open or keeps no files.
    pub fn open(opening: LobbyOpening, data: &ServerDir) -> Result<Self, LobbyOpenError> {
        let root = opening.server.os.entropy.random();
        let manifest = opening.packages.manifest();
        let player_slots =
            usize::try_from(manifest.player_slots()).expect("player slots fit usize");
        let tick_hz = manifest.tick_hz.default();
        let mut lobby = Self::new(LobbySetup {
            opening,
            seed_chain: SeedChain::new(root, SegmentCount::MAX),
            tick_hz,
            inputs: InputRules::LAN,
            player_slots,
        })?;
        lobby.keep_files(data)?;
        Ok(lobby)
    }

    /// A session of the mode `packages` holds, by the setup's rules, on a map of players of the
    /// map's player slots, teams and picks; an error when the mode does not run at the setup's
    /// tick rate or has not as many player slots, when a bot or an open player_slot names a player
    /// slot the session does not have or one already named, when no player slot is left to a
    /// player, when the host sets a visibility the mode does not leave it, when it picks a value of
    /// no option of the mode's, when it picks a player slot's value no choice of the mode's lists,
    /// when it picks a team the mode lacks or one past its most, and on a map of players when it
    /// picks a player slot's value or a team, or plans a player slot other than the map does.
    pub fn new(setup: LobbySetup) -> Result<Self, LobbyError> {
        let LobbySetup {
            opening:
                LobbyOpening {
                    packages,
                    bots,
                    open,
                    host,
                    options,
                    player_slot_picks,
                    teams,
                    server,
                    start,
                },
            seed_chain,
            tick_hz,
            inputs,
            player_slots,
        } = setup;
        let session_rules = SessionRules::of(&packages);
        // A map of players fixes the session's player slots: its person's a player's, which the
        // host may leave open, and every other a bot's, which the host may give a bot to play
        // (campaign.md, A map declares its players).
        let map = session_rules.map_players(PlayerSlotPlan::Player);
        let player_slots = map.as_ref().map_or(player_slots, |map| map.plans.len());
        let mut plan = vec![PlayerSlotPlan::Player; player_slots];
        let named = (bots
            .player_slots
            .iter()
            .map(|bot| (bot.player_slot, PlayerSlotPlan::Bot)))
        .chain(
            open.into_iter()
                .map(|player_slot| (player_slot, PlayerSlotPlan::Open)),
        );
        for (player_slot, kind) in named {
            let at = plan
                .get_mut(player_slot.index())
                .ok_or(LobbyError::NoSuchPlayerSlot(player_slot))?;
            if *at != PlayerSlotPlan::Player {
                return Err(LobbyError::PlayerSlotNamedTwice(player_slot));
            }
            *at = kind;
        }
        if let Some(map) = &map {
            for (at, &fixed) in plan.iter_mut().zip(&map.plans) {
                if fixed == PlayerSlotPlan::Bot && *at == PlayerSlotPlan::Player {
                    *at = PlayerSlotPlan::Bot;
                }
            }
        }
        let players = plan
            .iter()
            .filter(|&&plan| plan == PlayerSlotPlan::Player)
            .count();
        if players == 0 && start == LobbyStart::Players {
            return Err(LobbyError::NoPlayer);
        }
        let visibility = session_rules
            .visibility()
            .session(&host)
            .map_err(LobbyError::Visibility)?;
        let options =
            OptionPicks::named(session_rules.options(), &options).map_err(LobbyError::Options)?;
        let picks = if let Some(map) = map {
            if !player_slot_picks.is_empty() || !teams.is_empty() {
                return Err(LobbyError::Terms(TermsError::OtherPlayers));
            }
            HostPicks {
                options,
                ..map.picks
            }
        } else {
            let choices = &packages.data().choices;
            let player_slot_picks =
                PlayerSlotPicks::named(choices, player_slots, &player_slot_picks)
                    .map_err(LobbyError::PlayerSlotPicks)?;
            let teams = SlotTeams::named(&packages.manifest().teams, player_slots, &teams)
                .map_err(LobbyError::Teams)?;
            HostPicks {
                options,
                player_slots: player_slot_picks,
                teams,
            }
        };
        let OfferedTerms { terms, checked } = session_rules
            .terms(HostChoices {
                server_key: server.signer.public_key(),
                seed_commitment: seed_chain.commitment(),
                tick_hz,
                inputs,
                player_slots: plan,
                visibility: &visibility,
                picks: &picks,
            })
            .map_err(LobbyError::Terms)?;
        Ok(Self {
            offering: Offering::new(terms, &server),
            seed_chain,
            packages,
            players,
            start,
            bots,
            server,
            checked,
            files: None,
        })
    }

    /// Makes the session's directory under `data`, with its private record, a new journal and
    /// where snapshots go, and keeps its files: the journal follows the log from the match's
    /// start.
    pub fn keep_files(&mut self, data: &ServerDir) -> Result<(), KeepFilesError> {
        assert!(self.files.is_none(), "a session keeps one journal");
        let private = SessionPrivate {
            seed_chain: self.seed_chain.clone(),
        };
        let session = self.terms().session_id();
        let dir = SessionDir::create(data, session, &private).map_err(KeepFilesError::Dir)?;
        self.files = Some(dir.start().map_err(KeepFilesError::Journal)?);
        Ok(())
    }

    /// How many player slots players take: every player slot but the bots'.
    pub(crate) const fn players(&self) -> usize {
        self.players
    }

    /// The bots the server plays.
    pub(crate) const fn bots(&self) -> &ServerBots {
        &self.bots
    }

    /// The session's terms as the mode's rules made them.
    pub const fn checked(&self) -> &CheckedTerms {
        &self.checked
    }

    pub const fn terms(&self) -> &SessionTerms {
        self.offering.terms()
    }

    /// The packages of the session's mode.
    pub const fn packages(&self) -> &Arc<ModePackages> {
        &self.packages
    }

    /// The setup of the server that opened it.
    pub const fn server(&self) -> &ServerSetup {
        &self.server
    }

    pub(crate) const fn offering_mut(&mut self) -> &mut Offering {
        &mut self.offering
    }

    /// Seats the player of `link`, whose `delegation` the offering checked, in `world`: at the
    /// place their main key holds, whose older link is dismissed, or else at the next one, while
    /// a player slot is left.
    pub(crate) fn seat_player(
        &self,
        world: &mut World,
        link: Entity,
        delegation: Delegation,
    ) -> Result<(), JoinError> {
        let (mut joined, mut next, mut older) = (0, 0, None);
        for (holder, seat) in world.query::<(Entity, &Seat)>().iter(world) {
            if let Seat::Lobby(LobbySeat::Player {
                delegation: held,
                place,
            }) = seat
            {
                joined += 1;
                next = next.max(place + 1);
                if held.main_key() == delegation.main_key() {
                    older = Some((holder, *place));
                }
            }
        }
        let place = match older {
            Some((older, place)) => {
                info!(?older, "a newer login took the player's place");
                Seat::dismiss(world, older, Dismissed::Superseded);
                place
            }
            None if joined == self.players => return Err(JoinError::Full),
            None => {
                joined += 1;
                next
            }
        };
        let delegation = Box::new(delegation);
        Seat::Lobby(LobbySeat::Player { delegation, place }).apply(world.entity_mut(link));
        info!(
            link = link.to_bits(),
            joined,
            of = self.players,
            "a player joined"
        );
        Ok(())
    }

    /// Seats the spectator of `link`, which chose to watch `teams`, with `watching` spectators
    /// in the lobby, while a place is free: it watches the match once it starts.
    pub(crate) fn seat_spectator(
        &self,
        world: &mut World,
        link: Entity,
        teams: TeamSet,
        watching: usize,
    ) -> Result<(), JoinError> {
        let watching = Spectators::place(&self.checked.visibility, watching, teams)?;
        Seat::Lobby(LobbySeat::Spectator(watching)).apply(world.entity_mut(link));
        info!(link = link.to_bits(), "a spectator joined");
        Ok(())
    }

    /// Whether its match starts with `joined` players and `watching` spectators in it: every
    /// player slot taken and, of a watched lobby, its watcher joined.
    pub(crate) fn is_full(&self, joined: usize, watching: usize) -> bool {
        joined == self.players && (self.start == LobbyStart::Players || watching > 0)
    }

    /// Starts its match with the players seated in `seats`, one for each player slot the players
    /// take: they take those player slots in the order of their places.
    pub(crate) fn start<'s>(
        self,
        seats: impl IntoIterator<Item = (Entity, &'s Seat)>,
    ) -> StartedLobby {
        let mut joined: Vec<(u64, Entity, &Delegation)> = seats
            .into_iter()
            .filter_map(|(link, seat)| match seat {
                Seat::Lobby(LobbySeat::Player { delegation, place }) => {
                    Some((*place, link, &**delegation))
                }
                _ => None,
            })
            .collect();
        joined.sort_unstable_by_key(|&(place, ..)| place);
        let terms = self.offering.terms().clone();
        let mut joined = joined.into_iter();
        let mut clients = Vec::with_capacity(self.players);
        let mut player_slots = Vec::with_capacity(terms.player_slots.len());
        for (player_slot, plan) in (0..).map(PlayerSlot::new).zip(&terms.player_slots) {
            player_slots.push(match plan {
                PlayerSlotPlan::Player => {
                    let (_, link, delegation) =
                        joined.next().expect("a player for each player slot");
                    clients.push((player_slot, link));
                    PlayerSlotStart::player(delegation.clone())
                }
                PlayerSlotPlan::Bot => PlayerSlotStart::Bot,
                PlayerSlotPlan::Open => PlayerSlotStart::Open,
            });
        }
        assert!(
            joined.next().is_none(),
            "a lobby starts with one player for each player slot"
        );
        let header = SessionHeader {
            terms,
            player_slots,
        };
        let session = header.terms.session_id();
        let log = SessionLog::new(header)
            .expect("every delegation names this session, one main key each");
        info!(%session, players = clients.len(), "every player slot is taken; the match starts");
        StartedLobby {
            log,
            seeds: self.seed_chain.seeds(),
            files: self.files,
            clients,
            packages: self.packages,
            server: self.server,
            bots: self.bots,
            checked: self.checked,
        }
    }
}

#[cfg(test)]
mod tests;
