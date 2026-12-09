use std::time::Duration;

use bevy_app::App;
use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::lifecycle::{HookContext, Insert, Remove};
use bevy_ecs::observer::On;
use bevy_ecs::query::Without;
use bevy_ecs::system::{Commands, EntityCommand, Query, Res};
use bevy_ecs::world::{DeferredWorld, EntityWorldMut, World};
use campfire_common::{ChannelBinding, PlayerSlot};
use campfire_declarations::MatchFacts;
use campfire_host::Dismissed;
use campfire_host::Joined;
use campfire_host::LeaveMatch;
use campfire_host::MatchStart;
use campfire_host::WatchStart;
use campfire_net_connection::{Connected, Disconnect};
use campfire_net_link::Unlinked;
use campfire_net_messages::{MessageReceiver, MessageSender};
use campfire_net_timeline::Clock;
use campfire_players::{OutOfPlay, Player};
use campfire_protocol::{ConnectChallenge, Delegation};
use campfire_values::{PlayerView, Team};
use tracing::{debug, info};

use crate::close_code::CloseCode;
use crate::net_protocol::MatchChannel;
use crate::sim_server::viewer::{PlayStatus, Viewer, Watching};

/// How long a link may stay silent after its offer, which goes out as it connects, before the
/// server closes it (05-protocol-spec.md, Connection): an honest client answers the offer it
/// receives, so a connection that only keeps itself alive holds no link.
const ANSWER_WINDOW: Duration = Duration::from_secs(10);

/// How long the server keeps a dismissed link whose client has not ended it: many resends of a
/// reliable message over a link that loses its packets a while. Past it, the client is as good
/// as gone, or ignores the word, and the server ends the link itself.
const LINGER: Duration = Duration::from_secs(5);

/// A server link's place in its session, the one record of it (08-sessions.md, A link's seat
/// and the server's phase are each one enum): a connected link with none is still to be offered
/// the terms, and a link holds one only while it is connected. Immutable: a change inserts a new
/// one through its `EntityCommand`, and its hooks write what follows from it, the `Joined` that
/// opens the link's input channel and the `Viewer` its replication reads, and take them away
/// with it (08-sessions.md, What follows from a seat is written by its hooks).
#[derive(Component, Debug, Clone, PartialEq, Eq)]
#[component(immutable, on_insert = Seat::derive, on_remove = Seat::retire)]
pub(crate) enum Seat {
    /// Offered the terms, and still to answer.
    Offered(Offered),
    /// Joined, before the match starts.
    Lobby(LobbySeat),
    /// Plays `player_slot`, of `team`, in the running match: the link carries that player
    /// slot's inputs, and views the match as its player.
    Player { player_slot: PlayerSlot, team: Team },
    /// Watches the running match, or a replay.
    Spectator(Watching),
    /// Ended by the server, which told its client why.
    Dismissed(Dismissing),
}

/// The challenge a link was offered, the channel binding of its TLS session, which its answer
/// signs, and when the offer went out, in the server's real time. The offer goes once: its
/// channel is reliable, and a client reads what its link receives from the frame it is linked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Offered {
    pub(crate) challenge: ConnectChallenge,
    pub(crate) binding: ChannelBinding,
    pub(crate) sent: Duration,
}

/// A link's seat in the lobby.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LobbySeat {
    /// A player, by the delegation they joined with, at `place`: the lobby's players take the
    /// session's player slots in the order of their places, which is the order they joined in,
    /// and a newer login of a player's main key takes the place of the older. The delegation is
    /// boxed, as it is many times the size of every other seat.
    Player {
        delegation: Box<Delegation>,
        place: u64,
    },
    Spectator(Watching),
}

/// A link the server ends, for `dismissed`: the server told its client at `told`, in its real
/// time, and the client ends the link once the word arrives. The reliable channel sends the word
/// again while it is lost, so the server keeps the link, until `LINGER` after `told`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Dismissing {
    dismissed: Dismissed,
    told: Duration,
}

/// Takes the seat, unless the link holds an equal one: the one way a link's seat is set,
/// `commands.entity(link).queue(seat)` from a system and `seat.apply(world.entity_mut(link))`
/// from the world.
impl EntityCommand for Seat {
    type Out = ();

    fn apply(self, mut link: EntityWorldMut<'_>) {
        if link.get::<Self>() != Some(&self) {
            link.insert(self);
        }
    }
}

impl Seat {
    /// Frees the seat of each link that is no longer connected, and views each player's link
    /// again as its player goes out of play and comes back.
    pub(crate) fn follow(app: &mut App) {
        app.add_observer(Self::vacate);
        app.add_observer(
            |out: On<'_, '_, Insert<OutOfPlay>>,
             players: Query<'_, '_, &Player>,
             links: Query<'_, '_, (Entity, &Self)>,
             facts: Option<Res<'_, MatchFacts>>,
             mut commands: Commands<'_, '_>| {
                if let Ok(&player) = players.get(out.entity) {
                    let facts = facts.as_deref();
                    Self::view_again(&links, player, PlayStatus::Out, facts, &mut commands);
                }
            },
        );
        app.add_observer(
            |back: On<'_, '_, Remove<OutOfPlay>>,
             players: Query<'_, '_, &Player>,
             links: Query<'_, '_, (Entity, &Self)>,
             facts: Option<Res<'_, MatchFacts>>,
             mut commands: Commands<'_, '_>| {
                if let Ok(&player) = players.get(back.entity) {
                    let facts = facts.as_deref();
                    Self::view_again(&links, player, PlayStatus::Playing, facts, &mut commands);
                }
            },
        );
    }

    /// The player slot whose inputs its link carries, of a player's.
    pub(crate) const fn player_slot(&self) -> Option<PlayerSlot> {
        match *self {
            Self::Player { player_slot, .. } => Some(player_slot),
            _ => None,
        }
    }

    /// What its link watches, of a spectator's, in the lobby or of the match.
    pub(crate) const fn watching(&self) -> Option<Watching> {
        match *self {
            Self::Lobby(LobbySeat::Spectator(watching)) | Self::Spectator(watching) => {
                Some(watching)
            }
            _ => None,
        }
    }

    /// Seats `link` as the player `start` names, and tells its client the start: its player
    /// slot and team, the match's clock from the tick it plays on, and its chain, new or as the
    /// log holds it, which the one who places the player knows and no seat holds. The link
    /// learns the match from the next tick on, predicts its player slot's entities, as
    /// `KindShows` has it, and stands in its team's room.
    pub(crate) fn play(world: &mut World, link: Entity, start: MatchStart) {
        let MatchStart {
            player_slot, team, ..
        } = start;
        let mut link = world.entity_mut(link);
        link.get_mut::<MessageSender<MatchStart>>()
            .expect("a client link sends the match start")
            .send::<MatchChannel>(start);
        info!(
            player_slot = player_slot.get(),
            link = link.id().to_bits(),
            "a player took their player slot"
        );
        Self::Player { player_slot, team }.apply(link);
    }

    /// Seats `link` as a spectator that watches `watching`, and tells its client `start`, the
    /// match's clock from the next tick on.
    pub(crate) fn watch(world: &mut World, link: Entity, watching: Watching, start: WatchStart) {
        let mut link = world.entity_mut(link);
        link.get_mut::<MessageSender<WatchStart>>()
            .expect("a client link sends the watch start")
            .send::<MatchChannel>(start);
        info!(link = link.id().to_bits(), "a spectator watches");
        Self::Spectator(watching).apply(link);
    }

    /// Dismisses `link` for `dismissed`, a join the server refused or a player slot a newer
    /// login of its player took: its client is told at once, the link holds no place more, and
    /// it ends as `end_dismissed` has it. A link that is gone is left alone.
    pub(crate) fn dismiss(world: &mut World, link: Entity, dismissed: Dismissed) {
        let told = world.resource::<Clock>().now().elapsed();
        let Ok(mut link) = world.get_entity_mut(link) else {
            return;
        };
        if let Some(mut sender) = link.get_mut::<MessageSender<Dismissed>>() {
            sender.send::<MatchChannel>(dismissed);
        }
        Self::Dismissed(Dismissing { dismissed, told }).apply(link);
    }

    /// Closes each offered link still to answer `ANSWER_WINDOW` after its offer, with
    /// `CloseCode::Unanswered`.
    pub(crate) fn close_silent(
        clock: Res<'_, Clock>,
        links: Query<'_, '_, (Entity, &Self), Without<Unlinked>>,
        mut commands: Commands<'_, '_>,
    ) {
        let now = clock.now().elapsed();
        for (link, seat) in &links {
            if let Self::Offered(offered) = seat
                && now.saturating_sub(offered.sent) >= ANSWER_WINDOW
            {
                debug!(link = link.to_bits(), "the link left the offer unanswered");
                commands.trigger(Disconnect {
                    entity: link,
                    reason: CloseCode::Unanswered.app(),
                });
            }
        }
    }

    /// Ends each dismissed link whose client was told `LINGER` ago and has not ended it.
    pub(crate) fn end_dismissed(
        clock: Res<'_, Clock>,
        links: Query<'_, '_, (Entity, &Self), Without<Unlinked>>,
        mut commands: Commands<'_, '_>,
    ) {
        let now = clock.now().elapsed();
        for (link, seat) in &links {
            if let Self::Dismissed(dismissing) = seat
                && now.saturating_sub(dismissing.told) >= LINGER
            {
                commands.trigger(Disconnect {
                    entity: link,
                    reason: CloseCode::from(dismissing.dismissed).app(),
                });
            }
        }
    }

    /// Ends the link of each spectator's, lobby's or offered seat whose client asked to leave,
    /// with `CloseCode::Left`. A player's leave is the log's, which the live match takes in the
    /// order of the player slots, and a dismissed link ends with its dismissal's code.
    pub(crate) fn take_leaves(
        mut links: Query<'_, '_, (Entity, &Self, &mut MessageReceiver<LeaveMatch>)>,
        mut commands: Commands<'_, '_>,
    ) {
        for (link, seat, mut receiver) in &mut links {
            let leaves = matches!(seat, Self::Offered(_) | Self::Lobby(_) | Self::Spectator(_));
            if leaves && receiver.receive().count() > 0 {
                info!(link = link.to_bits(), "a link's client asked to leave");
                commands.trigger(Disconnect {
                    entity: link,
                    reason: CloseCode::Left.app(),
                });
            }
        }
    }

    /// Whether its link joined: the lobby, or the match, to play or to watch.
    const fn is_joined(&self) -> bool {
        matches!(
            self,
            Self::Lobby(_) | Self::Player { .. } | Self::Spectator(_)
        )
    }

    /// How its link views the match in `world`: as its player, as their entity stands, or as
    /// what a spectator watches; none of a link that views nothing.
    fn viewer(&self, world: &World) -> Option<Viewer> {
        match *self {
            Self::Player { player_slot, team } => Some(Viewer::of_player(world, player_slot, team)),
            _ => self.watching().map(Viewer::Spectator),
        }
    }

    /// Views again the link of `player`, of `status`, in a session of what `facts` hold, which
    /// changes its rooms and what each data filter gives it (10-replication-audiences.md, A
    /// player out of play sees what its team sees, or what a spectator sees): what it held of
    /// the other teams' entities leaves it as a unit that leaves vision does.
    fn view_again(
        links: &Query<'_, '_, (Entity, &Self)>,
        player: Player,
        status: PlayStatus,
        facts: Option<&MatchFacts>,
        commands: &mut Commands<'_, '_>,
    ) {
        let out = status.sees_as_spectator(facts.map(|facts| &facts.visibility));
        for (link, seat) in links {
            if let Self::Player { player_slot, team } = *seat
                && player_slot == player.player_slot()
            {
                commands.entity(link).insert(Viewer::Player(PlayerView {
                    player_slot,
                    team,
                    out,
                }));
            }
        }
    }

    /// Writes what the seat its link just took implies, and takes away what it does not: the
    /// `Joined` of a link that joined, and its `Viewer`. A part the link holds as the seat has
    /// it stays, so a change of seat that keeps its view leaves its rooms alone.
    fn derive(mut world: DeferredWorld<'_>, context: HookContext) {
        let link = context.entity;
        let seat = world
            .get::<Self>(link)
            .expect("on_insert runs on an entity with a seat");
        let (joined, viewer) = (seat.is_joined(), seat.viewer(&world));
        let was_joined = world.get::<Joined>(link).is_some();
        let was_viewer = world.get::<Viewer>(link).copied();
        let mut commands = world.commands();
        let mut link = commands.entity(link);
        match (was_joined, joined) {
            (false, true) => {
                link.insert(Joined);
            }
            (true, false) => {
                link.remove::<Joined>();
            }
            _ => {}
        }
        match viewer {
            Some(viewer) if was_viewer != Some(viewer) => {
                link.insert(viewer);
            }
            None if was_viewer.is_some() => {
                link.remove::<Viewer>();
            }
            _ => {}
        }
    }

    /// Takes away what a seat wrote, as its link loses it.
    fn retire(mut world: DeferredWorld<'_>, context: HookContext) {
        world
            .commands()
            .entity(context.entity)
            .try_remove::<(Joined, Viewer)>();
    }

    /// Frees the seat of a link that is no longer connected, so it holds no place and stands in
    /// no room: the connection layer despawns it as the frame ends, and its player or spectator
    /// comes back on a new one.
    fn vacate(
        removed: On<'_, '_, Remove<Connected>>,
        seats: Query<'_, '_, &Self>,
        mut commands: Commands<'_, '_>,
    ) {
        let link = removed.entity;
        let Ok(seat) = seats.get(link) else {
            return;
        };
        match seat {
            Self::Lobby(LobbySeat::Player { .. }) => {
                info!(
                    link = link.to_bits(),
                    "a player left the lobby; their place is free"
                );
            }
            Self::Lobby(LobbySeat::Spectator(_)) | Self::Spectator(_) => {
                info!(link = link.to_bits(), "a spectator's link ended");
            }
            Self::Offered(_) | Self::Player { .. } | Self::Dismissed(_) => {}
        }
        commands.entity(link).try_remove::<Self>();
    }
}

#[cfg(test)]
mod tests;
