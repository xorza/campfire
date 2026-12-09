use std::time::Duration;

use bevy_ecs::entity::{Entity, UniqueEntityArray};
use bevy_ecs::query::{With, Without};
use bevy_ecs::system::{Commands, Query};
use bevy_ecs::world::Mut;
use campfire_host::JoinError;
use campfire_host::ServerSetup;
use campfire_host::SessionOffer;
use campfire_host::SessionTimes;
use campfire_host::UnixClock;
use campfire_host::{Join, JoinRole};
use campfire_net_connection::{ClientOf, Connected};
use campfire_net_endpoint::LinkBinding;
use campfire_net_messages::{MessageReceiver, MultiMessageSender};
use campfire_protocol::{
    ConnectAnswer, ConnectChallenge, Delegation, Entropy, SessionTerms, Verifier,
};
use campfire_values::TeamSet;
use tracing::debug;

use crate::net_protocol::MatchChannel;
use crate::sim_server::seat::{Offered, Seat};

/// What the server offers each new link, and how it checks the answer: the session's terms, its
/// grace period and restore window, and a fresh challenge, which the player's session key signs
/// with the link's channel binding (08-sessions.md, The answer binds to the TLS session). The
/// lobby holds it before the start, and the match after it.
#[derive(Debug)]
pub(crate) struct Offering {
    /// What a link is offered: the terms and the times, every link's, and the challenge of the
    /// link offered last, which each offer writes before it goes.
    offer: SessionOffer,
    clock: UnixClock,
    entropy: Entropy,
    verifier: Verifier,
}

/// The connected links no offer went to.
pub(crate) type OfferLinks<'w, 's> = Query<
    'w,
    's,
    (Entity, Option<&'static LinkBinding>),
    (With<Connected>, With<ClientOf>, Without<Seat>),
>;

/// A link with a seat, and the joins it sent.
pub(crate) type JoinLink = (Entity, &'static Seat, &'static mut MessageReceiver<Join>);

/// The joins of one frame, checked: the links that answered to play, with their delegations, those
/// that answered to watch, with the teams they chose, and the links refused, with why.
#[derive(Debug, Default)]
pub(crate) struct CheckedJoins {
    /// In the order of the players' main keys, then their session keys.
    pub(crate) answered: Vec<(Entity, Delegation)>,
    pub(crate) watching: Vec<(Entity, TeamSet)>,
    pub(crate) refused: Vec<(Entity, JoinError)>,
}

impl CheckedJoins {
    pub(crate) const fn is_empty(&self) -> bool {
        self.answered.is_empty() && self.watching.is_empty() && self.refused.is_empty()
    }
}

impl Offering {
    /// The offering of a session of `terms` on the server of `server`.
    pub(crate) fn new(terms: SessionTerms, server: &ServerSetup) -> Self {
        Self {
            offer: SessionOffer {
                terms,
                times: server.times,
                challenge: ConnectChallenge::new([0; 32]),
            },
            clock: server.os.clock.clone(),
            entropy: server.os.entropy,
            verifier: Verifier::new(),
        }
    }

    pub(crate) const fn terms(&self) -> &SessionTerms {
        &self.offer.terms
    }

    pub(crate) const fn times(&self) -> SessionTimes {
        self.offer.times
    }

    /// Offers the terms and a fresh challenge to each of `links`, the connected links no offer
    /// went to, at `now`, the server's real time.
    pub(crate) fn offer(
        &mut self,
        now: Duration,
        links: &OfferLinks<'_, '_>,
        sender: &mut MultiMessageSender<'_, '_>,
        commands: &mut Commands<'_, '_>,
    ) {
        for (link, binding) in links {
            let mut challenge = [0; 32];
            self.entropy.fill(&mut challenge);
            self.offer.challenge = ConnectChallenge::new(challenge);
            let LinkBinding(binding) =
                *binding.expect("a connected link holds its session's binding");
            commands.entity(link).queue(Seat::Offered(Offered {
                challenge: self.offer.challenge,
                binding,
                sent: now,
            }));
            sender.send::<_, MatchChannel>(&self.offer, UniqueEntityArray::from([link]));
            debug!(link = link.to_bits(), "offered the terms");
        }
    }

    /// The join an offered link sent, with the link and its offer; none when it sent none, and
    /// of a link that holds another seat, whose joins are read no more.
    pub(crate) fn received(
        (link, seat, mut receiver): (Entity, &Seat, Mut<'_, MessageReceiver<Join>>),
    ) -> Option<(Entity, Offered, Join)> {
        let Seat::Offered(offered) = seat else {
            return None;
        };
        let join = receiver.receive().next()?;
        Some((link, *offered, join))
    }

    /// The delegation of `join`, when its session key answered the challenge `offered` over the
    /// link's channel binding, and it grants this session, not expired by the server's clock.
    pub(crate) fn check(
        &mut self,
        offered: &Offered,
        join: &Join,
    ) -> Result<Delegation, JoinError> {
        let delegation = Delegation::parse(&join.delegation).map_err(JoinError::Delegation)?;
        let answer = ConnectAnswer {
            challenge: &offered.challenge,
            binding: &offered.binding,
        };
        answer
            .check(
                &mut self.verifier,
                &self.offer.terms,
                &delegation,
                &join.answer,
                self.clock.unix_now(),
            )
            .map_err(JoinError::Connect)?;
        Ok(delegation)
    }

    /// Checks each of a frame's `joins`, each link's offer and join, into `checked`. A query gives
    /// the links in the order of its tables, which a link leaves as its parts change, so the
    /// answered ones go in an order of what they sent.
    pub(crate) fn check_all(
        &mut self,
        joins: impl Iterator<Item = (Entity, Offered, Join)>,
        checked: &mut CheckedJoins,
    ) {
        debug_assert!(checked.is_empty());
        for (link, offered, join) in joins {
            match (self.check(&offered, &join), join.role) {
                (Ok(delegation), JoinRole::Play) => checked.answered.push((link, delegation)),
                (Ok(_), JoinRole::Watch { teams }) => checked.watching.push((link, teams)),
                (Err(error), _) => checked.refused.push((link, error)),
            }
        }
        checked.answered.sort_by_key(|(_, delegation)| {
            (
                *delegation.main_key(),
                delegation.terms().session_key.serialize(),
            )
        });
    }
}
