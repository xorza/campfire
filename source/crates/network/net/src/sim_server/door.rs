use bevy_ecs::entity::Entity;
use bevy_ecs::query::QueryState;
use bevy_ecs::system::{Commands, Local, Res, ResMut};
use bevy_ecs::world::{Mut, World};
use campfire_host::Dismissed;
use campfire_host::JoinError;
use campfire_host::JoinRefused;
use campfire_log::LogEvent;
use campfire_net_messages::MultiMessageSender;
use campfire_net_timeline::Clock;

use crate::sim_server::offering::{CheckedJoins, JoinLink, OfferLinks, Offering};
use crate::sim_server::seat::Seat;
use crate::sim_server::server_session::ServerSession;
use crate::sim_server::spectators::Spectators;

/// The session's door, in each phase that admits links, the lobby, a live match and a replay: it
/// offers the terms to every new link, and seats each player and spectator that answers, where
/// its phase has a place for them. A seat is taken in the world at once, so a later join of the
/// frame reads the links as the earlier left them.
#[derive(Debug)]
pub(crate) struct Door;

impl Door {
    /// Offers the session's terms to each connected link no offer went to.
    pub(crate) fn offer_links(
        mut session: ResMut<'_, ServerSession>,
        clock: Res<'_, Clock>,
        links: OfferLinks<'_, '_>,
        mut sender: MultiMessageSender<'_, '_>,
        mut commands: Commands<'_, '_>,
    ) {
        // A frame with no new link changes nothing of the session.
        if links.is_empty() {
            return;
        }
        if let Some(offering) = session.offering_mut() {
            offering.offer(clock.now().elapsed(), &links, &mut sender, &mut commands);
        }
    }

    /// Takes the join of each offered link that answered: the refused ones dismissed, then each
    /// spectator seated while a place is free, then each player, in `Offering::check_all`'s
    /// order; a join its phase has no place for is dismissed with why.
    pub(crate) fn take_joins(
        world: &mut World,
        links: &mut QueryState<JoinLink>,
        mut checked: Local<'_, CheckedJoins>,
    ) {
        let mut answers = links.iter(world).filter(|(_, seat, receiver)| {
            matches!(seat, Seat::Offered(_)) && receiver.has_messages()
        });
        if answers.next().is_none() {
            return;
        }
        let mut watching = Spectators::count(links.iter(world).map(|(_, seat, _)| seat));
        world.resource_scope(|world, mut session: Mut<'_, ServerSession>| {
            let Some(offering) = session.offering_mut() else {
                // No phase that offers: what an offered link still sends is read by no one.
                return;
            };
            let joins = links.iter_mut(world).filter_map(Offering::received);
            offering.check_all(joins, &mut checked);
            for (link, error) in checked.refused.drain(..) {
                Self::refuse(world, link, error);
            }
            for (link, teams) in checked.watching.drain(..) {
                match session.seat_spectator(world, link, teams, watching) {
                    Ok(()) => watching += 1,
                    Err(error) => Self::refuse(world, link, error),
                }
            }
            for (link, delegation) in checked.answered.drain(..) {
                if let Err(error) = session.seat_player(world, link, delegation) {
                    Self::refuse(world, link, error);
                }
            }
        });
    }

    /// Refuses the join of `link` for `error`, logged, and dismisses the link.
    fn refuse(world: &mut World, link: Entity, error: JoinError) {
        JoinRefused {
            link: link.to_bits(),
            error,
        }
        .log();
        Seat::dismiss(world, link, Dismissed::JoinRefused);
    }
}
