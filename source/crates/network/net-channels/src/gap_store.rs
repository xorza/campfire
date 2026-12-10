use std::collections::BTreeMap;

use crate::channel_message::ChannelMessage;
use crate::message_id::MessageId;
use crate::receive_budget::{Charge, ReceiveBudget};

/// What a reliable channel holds past a gap after the id it waits for, by id: an entry and the
/// bytes it owns are charged to the receive budget, its share of the store's nodes included, and
/// given back as it goes (11-net-stack/transport.md, Each link's `Channels` has one receive
/// budget). A B-tree, so each insert and each take costs `O(log n)` in whatever order a peer sends
/// its ids, where a sorted list moves half its entries for each one in its middle.
#[derive(Debug)]
pub(crate) struct GapStore<T> {
    /// Each entry by its id's bits: the store finds an id, and orders nothing by it.
    entries: BTreeMap<u16, T>,
    /// What the entries were charged, each its [`Self::cost`].
    held: Charge,
}

/// An entry of a [`GapStore`].
pub(crate) trait GapEntry {
    fn id(&self) -> MessageId;

    /// The bytes the entry owns past its slot.
    fn owned_len(&self) -> usize;
}

impl GapEntry for MessageId {
    fn id(&self) -> MessageId {
        *self
    }

    fn owned_len(&self) -> usize {
        0
    }
}

impl GapEntry for ChannelMessage {
    fn id(&self) -> MessageId {
        self.message_id.expect("a reliable message has an id")
    }

    fn owned_len(&self) -> usize {
        self.bytes.len()
    }
}

impl<T> Default for GapStore<T> {
    fn default() -> Self {
        Self {
            entries: BTreeMap::new(),
            held: Charge::NONE,
        }
    }
}

impl<T: GapEntry> GapStore<T> {
    /// The bytes an entry's slot takes at most.
    pub(crate) const SLOT: usize = ReceiveBudget::slot::<u16, T>();

    /// The bytes `entry` holds against the receive budget: its slot and what it owns.
    pub(crate) fn cost(entry: &T) -> usize {
        Self::SLOT + entry.owned_len()
    }

    /// Whether the store holds `id`.
    pub(crate) fn contains(&self, id: MessageId) -> bool {
        self.entries.contains_key(&id.0)
    }

    /// Stores `entry`, which is not held, with the `charge` of its cost.
    pub(crate) fn insert(&mut self, entry: T, charge: Charge) {
        debug_assert_eq!(
            charge.bytes(),
            Self::cost(&entry),
            "an entry comes with the charge of its cost"
        );
        self.held.add(charge);
        let held = self.entries.insert(entry.id().0, entry);
        debug_assert!(held.is_none(), "an entry is stored once");
    }

    /// Takes the entry of `id`, when the store holds it, and gives its charge back to `budget`.
    pub(crate) fn pop(&mut self, id: MessageId, budget: &mut ReceiveBudget) -> Option<T> {
        let entry = self.entries.remove(&id.0)?;
        budget.release(self.held.split(Self::cost(&entry)));
        Some(entry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::receive_budget::Reservation;
    use bytes::Bytes;
    use campfire_net_core::NetTick;

    /// An id's slot is `3 · (2 + 2) + 16` = 28 bytes: ids 5, 3 and 65,535 hold 84; the store
    /// takes only an id it holds, in any order, and holds nothing once each is taken, nor does
    /// its budget. An id past the wrap of 65,536 is an id like any other.
    #[test]
    fn a_store_takes_its_ids_in_any_order_and_charges_each_slot() {
        assert_eq!(GapStore::<MessageId>::SLOT, 28);
        let mut store = GapStore::default();
        let mut budget = ReceiveBudget::new(usize::MAX);
        for id in [5, 3, u16::MAX] {
            let charge = budget.reserve(Reservation::Limited, 28).unwrap();
            store.insert(MessageId(id), charge);
        }
        assert_eq!((store.held.bytes(), budget.held()), (3 * 28, 3 * 28));
        assert!(store.contains(MessageId(u16::MAX)) && !store.contains(MessageId(4)));
        assert_eq!(store.pop(MessageId(4), &mut budget), None);
        for id in [u16::MAX, 3, 5] {
            assert_eq!(store.pop(MessageId(id), &mut budget), Some(MessageId(id)));
        }
        assert_eq!((store.held.bytes(), budget.held()), (0, 0));
    }

    /// A message's entry costs its slot and its 4 bytes, which it holds until it is taken.
    #[test]
    fn a_message_costs_its_slot_and_its_bytes() {
        let message = ChannelMessage {
            tick: NetTick::new(0),
            bytes: Bytes::from_static(b"four"),
            message_id: Some(MessageId(1)),
        };
        let cost = GapStore::<ChannelMessage>::SLOT + 4;
        assert_eq!(GapStore::cost(&message), cost);
        let mut store = GapStore::default();
        let mut budget = ReceiveBudget::new(cost);
        let charge = budget.reserve(Reservation::Limited, cost).unwrap();
        store.insert(message.clone(), charge);
        assert_eq!((store.held.bytes(), budget.held()), (cost, cost));
        assert_eq!(store.pop(MessageId(1), &mut budget), Some(message));
        assert_eq!((store.held.bytes(), budget.held()), (0, 0));
    }
}
