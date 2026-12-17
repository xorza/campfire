use std::time::Duration;

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::With;
use bevy_ecs::system::{Commands, Query, Res};
use campfire_host::{ChatHeard, ChatSay, ChatTo};
use campfire_net_messages::{MessageReceiver, MessageSender};
use campfire_net_timeline::Clock;
use campfire_values::{Relation, Relations, Team};

use crate::net_protocol::MatchChannel;
use crate::sim_server::seat::Seat;

/// The server's chat (control-bar.md, Chat): a service beside the match, which no log holds and
/// no tick waits for. A link that plays a player slot says lines, each passed to those it is to:
/// every player and spectator, or the players of its team and of the teams friendly to it; a line
/// within `TALK_INTERVAL` of the link's last is dropped, as Source's `Host_Say` drops one within
/// its `talk_interval`, so one link cannot make the server send a flood to every other.
#[derive(Debug)]
pub(crate) struct ChatRelay;

/// When a link last said a line that went out, in the server's real time.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LastSaid(Duration);

/// The least time between two lines of one link that both go out: Source SDK 2013's
/// `talk_interval` of 0.66 s.
const TALK_INTERVAL: Duration = Duration::from_millis(660);

impl ChatRelay {
    /// Passes each line a player's link said to the links it is to; drops one
    /// of a link that plays no player slot, or within `TALK_INTERVAL` of its last.
    pub(crate) fn relay(
        mut speakers: Query<
            '_,
            '_,
            (
                Entity,
                &Seat,
                &mut MessageReceiver<ChatSay>,
                Option<&LastSaid>,
            ),
        >,
        (links, seats): (Query<'_, '_, Entity, With<Seat>>, Query<'_, '_, &Seat>),
        (relations, clock): (Query<'_, '_, &Relations>, Res<'_, Clock>),
        mut sender: MessageSender<'_, '_>,
        mut commands: Commands<'_, '_>,
    ) {
        let now = clock.now().elapsed();
        let relations = relations.single().ok();
        let friendly = |of: Team, other: Team| {
            relations.map_or(of == other, |relations| {
                relations.between(of, other) == Relation::Friendly
            })
        };
        for (speaker, seat, mut receiver, last) in &mut speakers {
            let mut last = last.map(|&LastSaid(at)| at);
            for ChatSay { to: audience, text } in receiver.receive() {
                let &Seat::Player { player_slot, team } = seat else {
                    continue;
                };
                if last.is_some_and(|at| now.saturating_sub(at) < TALK_INTERVAL) {
                    continue;
                }
                last = Some(now);
                let hears = |&link: &Entity| match (audience, seats.get(link)) {
                    (ChatTo::Everyone, Ok(Seat::Player { .. } | Seat::Spectator(_))) => true,
                    (ChatTo::Allies, Ok(&Seat::Player { team: other, .. })) => {
                        friendly(team, other)
                    }
                    _ => false,
                };
                let heard = ChatHeard {
                    from: player_slot,
                    text,
                };
                sender.send::<_, MatchChannel>(&heard, links.iter().filter(hears));
                commands.entity(speaker).insert(LastSaid(now));
            }
        }
    }
}

#[cfg(test)]
mod tests;
