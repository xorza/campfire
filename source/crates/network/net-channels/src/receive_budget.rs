use campfire_vitals::{Peak, PeakSummary, SampleWindow};

/// One link's receive budget (11-net-stack/transport.md, Each link's `Channels` has one receive
/// budget).
///
/// The budget bounds the bytes a link's receive side holds for messages it can not deliver yet:
/// reassembly buffers, and messages waiting behind a gap. It counts what it charged, and a store
/// it has no room for is refused: its packet gets no ack, so its sender sends it again once
/// deliveries free room. GameNetworkingSockets' `RecvBufferSize` and ENet's `maximumWaitingData`
/// work the same way.
#[derive(Debug)]
pub(crate) struct ReceiveBudget {
    /// The most the limited reservations hold together.
    limit: usize,
    /// The bytes of every charge not given back.
    held: usize,
    /// The most `held` reached, against `limit`.
    peak: Peak,
}

/// Bytes the budget was charged for. Only [`ReceiveBudget`] makes one of any bytes, and what is
/// stored holds its own until it gives it back, so no store assumes that another charged for it
/// (11-net-stack/transport.md, A charge travels with what it paid for).
#[derive(Debug, PartialEq, Eq)]
#[must_use]
pub(crate) struct Charge(usize);

/// How a store of held bytes is charged to the receive budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reservation {
    /// Refused when the budget has no room for it.
    Limited,
    /// Charged even past the limit: for the partial of the message an ordered channel delivers
    /// next, without which nothing waiting behind it can be delivered to free room.
    Head,
}

/// The default receive budget, 1 MiB: twice the default `max_message_len`, which admits the
/// largest reassembly buffer a peer can describe.
pub(crate) const DEFAULT_RECEIVE_BUDGET: usize = 1024 * 1024;

impl Charge {
    /// The charge of nothing, which what is stored starts with.
    pub(crate) const NONE: Self = Self(0);

    /// Takes the whole charge out, and leaves none.
    pub(crate) const fn take(&mut self) -> Self {
        core::mem::replace(self, Self::NONE)
    }

    pub(crate) const fn bytes(&self) -> usize {
        self.0
    }

    /// Joins `other` to this charge.
    pub(crate) const fn add(&mut self, other: Self) {
        self.0 += other.0;
    }

    /// Splits `bytes` off this charge, which holds them.
    pub(crate) const fn split(&mut self, bytes: usize) -> Self {
        self.0 -= bytes;
        Self(bytes)
    }
}

impl ReceiveBudget {
    pub(crate) const fn new(limit: usize) -> Self {
        Self {
            limit,
            held: 0,
            peak: Peak::new(Self::wide(limit)),
        }
    }

    /// One slot of a `BTreeMap<K, V>` with its share of the nodes: std's B-tree node holds at
    /// least 5 of its 11 keys and values beside 16 bytes of links, and an inner one 12 edges more
    /// for at least 6 nodes below, so an entry's share of the nodes is under 2.6 times its key and
    /// value and 8 bytes, which `3 · (key + value) + 16` bounds.
    pub(crate) const fn slot<K, V>() -> usize {
        3 * (size_of::<K>() + size_of::<V>()) + 16
    }

    /// The most the limited reservations hold together.
    pub(crate) const fn limit(&self) -> usize {
        self.limit
    }

    /// The bytes of every charge not given back.
    pub(crate) const fn held(&self) -> usize {
        self.held
    }

    /// Charges `bytes` as `reservation` asks; none when a limited one has no room for them.
    pub(crate) const fn reserve(
        &mut self,
        reservation: Reservation,
        bytes: usize,
    ) -> Option<Charge> {
        match reservation {
            Reservation::Limited if bytes > self.limit.saturating_sub(self.held) => None,
            Reservation::Limited | Reservation::Head => {
                self.held += bytes;
                self.peak.record(Self::wide(self.held));
                Some(Charge(bytes))
            }
        }
    }

    /// The most the budget held in `window`, against its limit.
    pub(crate) const fn take_peak(&mut self, window: SampleWindow) -> PeakSummary {
        self.peak.take(window, Self::wide(self.held))
    }

    /// `bytes` in 64 bits, which hold every `usize` of the 64-bit targets the engine runs on;
    /// a cast, as a `const fn` calls no `TryFrom`.
    const fn wide(bytes: usize) -> u64 {
        bytes as u64
    }

    /// Gives `charge` back.
    pub(crate) const fn release(&mut self, charge: Charge) {
        self.held -= charge.0;
    }

    /// Gives back all of `charge` but `bytes`, which it holds: what a message keeps of its
    /// partial's charge as it moves to a slot past a gap.
    pub(crate) const fn shrink(&mut self, mut charge: Charge, bytes: usize) -> Charge {
        let kept = charge.split(bytes);
        self.release(charge);
        kept
    }

    /// Forgets every charge, as a reset that drops everything stored does.
    pub(crate) const fn clear(&mut self) {
        self.held = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A limit of 10 bytes takes 6 then 4 and refuses 1 more; a head reservation is charged
    /// past it, and what is given back makes room again. A charge of 5 shrinks to 2 by giving 3
    /// back, and joins and splits by its bytes.
    #[test]
    fn a_limited_reservation_is_refused_past_the_limit_and_a_head_one_is_not() {
        let mut budget = ReceiveBudget::new(10);
        let six = budget.reserve(Reservation::Limited, 6).unwrap();
        let mut held = budget.reserve(Reservation::Limited, 4).unwrap();
        assert_eq!(budget.reserve(Reservation::Limited, 1), None);
        assert_eq!(budget.reserve(Reservation::Limited, 0), Some(Charge(0)));
        let head = budget.reserve(Reservation::Head, 5).unwrap();
        assert_eq!((head.bytes(), budget.held(), budget.limit()), (5, 15, 10));
        assert_eq!(budget.reserve(Reservation::Limited, 1), None);

        let head = budget.shrink(head, 2);
        assert_eq!((head.bytes(), budget.held()), (2, 12));
        held.add(head);
        assert_eq!(held, Charge(6));
        let two = held.split(2);
        assert_eq!((held.bytes(), two.bytes()), (4, 2));
        for charge in [six, held, two] {
            budget.release(charge);
        }
        assert_eq!(budget.held(), 0);
        assert_eq!(budget.reserve(Reservation::Limited, 10), Some(Charge(10)));
        assert_eq!(budget.held(), 10);
        budget.clear();
        assert_eq!(budget.held(), 0);
    }

    /// A slot of a 2-byte key and a 2-byte value is `3 · (2 + 2) + 16` = 28 bytes.
    #[test]
    fn a_slot_is_three_entries_and_two_words() {
        assert_eq!(ReceiveBudget::slot::<u16, u16>(), 28);
    }
}
