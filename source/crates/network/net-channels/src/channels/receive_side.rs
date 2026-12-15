use bytes::Bytes;
use campfire_net_bytes::{Reader, ToBytes};
use campfire_net_core::{Instant, NetId, NetTick, TickInstant};
use campfire_net_payload::{OpenedPayload, PacketSessionQueues, PayloadKind};
use campfire_vitals::Counter;
use tracing::trace;

use crate::channel_receiver::{BufferOutcome, ChannelReceiver};
use crate::channel_slots::ChannelSlots;
use crate::error::ReceiveError;
use crate::fragment_body::FragmentBody;
use crate::packet_kind::PacketKind;
use crate::receive_budget::{DEFAULT_RECEIVE_BUDGET, ReceiveBudget};
use crate::single_body::SingleBody;
use crate::tick_decoder::TickDecoder;

/// What became of one received packet whose bytes keep the protocol; a protocol violation is the
/// `Err` of [`ReceiveSide::read_packet`], which closes the link (11-net-stack/transport.md, A
/// received packet ends one of three ways).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PacketOutcome {
    /// The payload reached its channels, and the frame accepts the packet, which the packet session
    /// then acknowledges.
    Admitted { remote: TickInstant },
    /// The receive budget had no room for a message it carries. It is not accepted, so the
    /// peer finds it lost and sends its reliable messages again once deliveries free room.
    OverBudget,
}

/// A whole message its channel can not tell from its copy, which waits for its packet's end.
#[derive(Debug)]
struct Unmarked {
    channel_id: NetId,
    single: SingleBody,
}

/// A packet's fragment, of a channel that can not tell a message it completed from its copy,
/// which waits for its packet's end as [`Unmarked`] does.
#[derive(Debug)]
struct UnmarkedFragment {
    channel_id: NetId,
    fragment: FragmentBody,
}

/// What a link's channels receive: the channels, the tick of each packet and the one budget of
/// what they hold.
#[derive(Debug)]
pub(crate) struct ReceiveSide {
    pub(crate) receivers: ChannelSlots<ChannelReceiver>,
    /// Reads each received packet's tick.
    tick_decoder: TickDecoder,
    /// The bytes the channels hold for messages they can not deliver yet: partial messages being
    /// reassembled, and messages waiting behind a gap. A packet with a message it has no room
    /// for is not accepted, so the packet session sends no ACK for it and the peer sends its
    /// reliable messages again once it finds the packet lost.
    pub(crate) budget: ReceiveBudget,
    /// The whole messages of the packet being read that carry no id, kept with its capacity.
    unmarked: Vec<Unmarked>,
    /// The packets the packet session opened.
    pub(crate) received_packets: Counter,
    /// Their bytes.
    pub(crate) received_bytes: Counter,
}

impl Default for ReceiveSide {
    fn default() -> Self {
        Self {
            receivers: ChannelSlots::default(),
            tick_decoder: TickDecoder::default(),
            budget: ReceiveBudget::new(DEFAULT_RECEIVE_BUDGET),
            unmarked: Vec::new(),
            received_packets: Counter::default(),
            received_bytes: Counter::default(),
        }
    }
}

impl ReceiveSide {
    /// The bytes the channels hold against the receive budget.
    pub(crate) const fn held(&self) -> usize {
        self.budget.held()
    }

    /// The most a peer can make the channels hold: the budget, and past it the partial of the
    /// message each ordered channel delivers next (11-net-stack/transport.md, A link holds its
    /// budget and one partial for each ordered channel at most).
    pub(crate) fn held_max(&self) -> usize {
        self.budget.limit()
            + self
                .receivers
                .iter()
                .map(ChannelReceiver::held_past_budget)
                .sum::<usize>()
    }

    /// A new packet session, whose tick has no reference yet.
    pub(crate) const fn link(&mut self) {
        self.tick_decoder.reset();
    }

    /// Drops every partial and completed message, as a link that disconnected needs.
    pub(crate) fn reset(&mut self) {
        self.receivers.iter_mut().for_each(ChannelReceiver::reset);
        self.budget.clear();
        self.tick_decoder.reset();
    }

    /// Reads each packet the packet session opened into the channels at `now`, accepts each one
    /// they admitted, and returns the latest remote instant of those. A packet that breaks the
    /// protocol ends the reading: the link ends, and its other packets go unread.
    pub(crate) fn read(
        &mut self,
        queues: &mut PacketSessionQueues,
        now: Instant,
    ) -> Result<Option<TickInstant>, ReceiveError> {
        for receiver in self.receivers.iter_mut() {
            receiver.update(now, &mut self.budget);
        }
        let mut largest = None;
        while let Some(OpenedPayload {
            number,
            kind,
            payload,
        }) = queues.pop_opened()
        {
            // The packet session is the last receive stage that changes a payload in place. Freeze
            // here so transport parsing can retain cheap immutable subslices.
            match self.read_packet(kind, payload.freeze()) {
                Ok(PacketOutcome::Admitted { remote }) => {
                    queues.accept(number);
                    largest = largest.max(Some(remote));
                }
                Ok(PacketOutcome::OverBudget) => {
                    trace!("refused a packet over the receive budget");
                }
                Err(error) => {
                    drop(queues.opened());
                    return Err(error);
                }
            }
        }
        debug_assert!(
            self.held() <= self.held_max(),
            "the channels hold {} bytes past their most, {}",
            self.held(),
            self.held_max()
        );
        Ok(largest)
    }

    /// Reads one packet of `kind`, as its packet session opened it, into the channels.
    ///
    /// The packet session dropped every copy and replay of a packet it accepted, but a packet
    /// the budget refuses is not accepted, and its copy is read again. A channel that gives each
    /// message an id refuses the copy of what it stored; an unordered unreliable channel keeps
    /// no id past a delivery, so its whole messages, and a fragment, which may complete one,
    /// reach it only once nothing else of the packet can refuse it (11-net-stack/transport.md,
    /// A refused packet delivers nothing its copy would deliver again).
    pub(crate) fn read_packet(
        &mut self,
        kind: PayloadKind,
        packet: Bytes,
    ) -> Result<PacketOutcome, ReceiveError> {
        let outcome = self.store_packet(kind, packet);
        // A refusal or a violation leaves the messages that waited for the packet's end.
        self.unmarked.clear();
        outcome
    }

    fn store_packet(
        &mut self,
        kind: PayloadKind,
        packet: Bytes,
    ) -> Result<PacketOutcome, ReceiveError> {
        let packet_len = packet.len();
        self.received_packets.add(1);
        self.received_bytes
            .add(u64::try_from(packet_len).expect("a packet's length fits 64 bits"));
        let packet_kind = PacketKind::try_from(kind)?;
        let mut cursor = Reader::from(packet);
        let remote = self.tick_decoder.read(&mut cursor)?;
        let tick = remote.tick();
        trace!(
            target: "campfire_net_debug::transport",
            kind = "packet_recv",
            remote_tick = tick.get(),
            bytes = packet_len,
            ?packet_kind,
            "received transport packet"
        );

        let mut unmarked_fragment = None;
        if packet_kind == PacketKind::DataFragment {
            let channel_id = NetId::from_bytes(&mut cursor)?;
            let fragment_body = FragmentBody::from_bytes(&mut cursor)?;
            trace!(
                target: "campfire_net_debug::transport",
                kind = "channel_recv_fragment",
                remote_tick = tick.get(),
                channel_id = channel_id.get(),
                bytes = fragment_body.bytes.len(),
                "received channel fragment"
            );
            let receiver = self
                .receivers
                .get_mut(channel_id)
                .ok_or(ReceiveError::UnknownChannel(channel_id))?;
            receiver.count(fragment_body.bytes.len());
            if !receiver.marks_copies() {
                unmarked_fragment = Some(UnmarkedFragment {
                    channel_id,
                    fragment: fragment_body,
                });
            } else if receiver.receive_fragment(fragment_body, tick, &mut self.budget)?
                == BufferOutcome::OverBudget
            {
                return Ok(PacketOutcome::OverBudget);
            }
        }
        while cursor.has_remaining() {
            let channel_id = NetId::from_bytes(&mut cursor)?;
            let messages = cursor.read_u8()?;
            if messages == 0 {
                return Err(ReceiveError::EmptyBatch);
            }
            trace!(
                target: "campfire_net_debug::transport",
                kind = "channel_recv_batch",
                remote_tick = tick.get(),
                channel_id = channel_id.get(),
                messages,
                "received channel message batch"
            );
            let receiver = self
                .receivers
                .get_mut(channel_id)
                .ok_or(ReceiveError::UnknownChannel(channel_id))?;
            let tag = receiver.single_tag();
            let marks_copies = receiver.marks_copies();
            for _ in 0..messages {
                let single = SingleBody::read(&mut cursor, tag)?;
                trace!(
                    target: "campfire_net_debug::transport",
                    kind = "channel_recv_message",
                    remote_tick = tick.get(),
                    channel_id = channel_id.get(),
                    bytes = single.bytes.len(),
                    "received channel message bytes"
                );
                receiver.count(single.bytes.len());
                if !marks_copies {
                    self.unmarked.push(Unmarked { channel_id, single });
                } else if receiver.receive_single(single, tick, &mut self.budget)?
                    == BufferOutcome::OverBudget
                {
                    return Ok(PacketOutcome::OverBudget);
                }
            }
        }
        // The one store left that the budget may refuse, before the ones it never does.
        if let Some(UnmarkedFragment {
            channel_id,
            fragment,
        }) = unmarked_fragment
        {
            let receiver = self
                .receivers
                .get_mut(channel_id)
                .expect("the packet's read found the channel");
            if receiver.receive_fragment(fragment, tick, &mut self.budget)?
                == BufferOutcome::OverBudget
            {
                return Ok(PacketOutcome::OverBudget);
            }
        }
        self.deliver_unmarked(tick)?;
        Ok(PacketOutcome::Admitted { remote })
    }

    /// Delivers the whole messages that waited for their packet's admission, in its order.
    fn deliver_unmarked(&mut self, tick: NetTick) -> Result<(), ReceiveError> {
        for Unmarked { channel_id, single } in self.unmarked.drain(..) {
            let stored = self
                .receivers
                .get_mut(channel_id)
                .expect("the packet's read found the channel")
                .receive_single(single, tick, &mut self.budget)?;
            debug_assert_eq!(
                stored,
                BufferOutcome::Stored,
                "a channel that holds nothing past a packet refuses nothing"
            );
        }
        Ok(())
    }
}
