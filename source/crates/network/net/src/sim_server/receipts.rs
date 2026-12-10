use std::time::Duration;

use bevy_ecs::entity::Entity;
use bevy_ecs::system::Query;
use campfire_common::{PlayerSlot, Tick};
use campfire_host::JournalWatch;
use campfire_net_messages::MessageSender;
use campfire_protocol::{DurableHead, Receipt, SessionId, SignedReceipt};
use campfire_runner::Session;

use crate::net_protocol::MatchChannel;
use crate::sim_server::seat::Seat;

/// How often the server gives receipts.
const INTERVAL: Duration = Duration::from_secs(1);

/// The receipts the server gave: about once a second, for each seated player whose chain stands
/// further in the journal's synced records than their last receipt said, the server signs where
/// it stands and sends it.
#[derive(Debug)]
pub(crate) struct Receipts {
    /// The last durable head each player slot's player got a receipt of, by player slot.
    given: Vec<Option<DurableHead>>,
    /// When the next round goes out, by the server's real clock.
    next: Duration,
}

impl Receipts {
    pub(crate) fn new(player_slots: u32) -> Self {
        Self {
            given: vec![None; usize::try_from(player_slots).expect("player slots fit usize")],
            next: Duration::ZERO,
        }
    }

    /// Whether a round goes out at `now`, by the server's real clock: the next one then goes
    /// out `INTERVAL` later.
    pub(crate) fn is_due(&mut self, now: Duration) -> bool {
        if now < self.next {
            return false;
        }
        self.next = now + INTERVAL;
        true
    }

    /// Gives each player seated at one of `links` whose durable head moved, in the records
    /// `journal` synced, a receipt of it, which `session`'s signer signs.
    pub(crate) fn give(
        &mut self,
        session: &mut Session,
        journal: &JournalWatch,
        links: &Query<'_, '_, (Entity, &Seat)>,
        sender: &mut MessageSender<'_, '_>,
    ) {
        session
            .journal_mut()
            .expect("a session with a journal's watch keeps its journal")
            .advance_durable(journal.0.durable());
        let signer = session
            .signer()
            .expect("a server's session holds its signer");
        let log = session.log();
        let journal = session
            .journal()
            .expect("a session with a journal's watch keeps its journal");
        for (link, seat) in links {
            let Some(player_slot) = seat.player_slot() else {
                continue;
            };
            let Some(head) = journal.durable_head(player_slot) else {
                continue;
            };
            let given = &mut self.given[player_slot.index()];
            if *given == Some(head) {
                continue;
            }
            let receipt = Self::receipt(log.session_id(), player_slot, log.next_tick(), head);
            let signed = SignedReceipt {
                receipt,
                signature: signer.sign(&receipt),
            };
            sender.send::<_, MatchChannel>(&signed, [link]);
            *given = Some(head);
        }
    }

    const fn receipt(
        session_id: SessionId,
        player_slot: PlayerSlot,
        tick: Tick,
        head: DurableHead,
    ) -> Receipt {
        Receipt {
            session_id,
            player_slot,
            delegation: head.delegation,
            tick,
            seq: head.seq,
            head: head.head,
        }
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use std::time::Duration;

    use crate::sim_server::receipts::Receipts;

    impl Receipts {
        /// Makes the next round go out in the server's next update, as if its second passed.
        pub(crate) const fn due_now(&mut self) {
            self.next = Duration::ZERO;
        }

        /// Holds the next round until `due_now`, so a test, not the real clock, says when it
        /// goes out.
        pub(crate) const fn hold(&mut self) {
            self.next = Duration::MAX;
        }
    }
}
