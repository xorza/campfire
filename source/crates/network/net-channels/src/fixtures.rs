//! What the crate's tests share.

use bytes::{Bytes, BytesMut};
use campfire_net_core::{Instant, NetId, TickInstant};
use campfire_net_payload::{OpenedPayload, OutgoingPayload, PacketNumber, PacketSessionQueues};

use crate::channel::Channel;
use crate::channel_mode::ChannelMode;
use crate::channel_setup::ChannelSetup;
use crate::channels::Channels;
use crate::error::ReceiveError;
use crate::packet::DEFAULT_MAX_PAYLOAD;
use crate::send_gate::SendGate;

/// The channel of a test of one channel.
#[derive(Debug)]
pub(crate) struct LoneChannel;
impl Channel for LoneChannel {}

/// The ordered channel of [`LinkedChannels`].
#[derive(Debug)]
pub(crate) struct OrderedChannel;
impl Channel for OrderedChannel {}

/// The unordered channel of [`LinkedChannels`].
#[derive(Debug)]
pub(crate) struct UnorderedChannel;
impl Channel for UnorderedChannel {}

/// A packet session's queues that carry packets of [`DEFAULT_MAX_PAYLOAD`] within a budget of
/// `budget`.
pub(crate) fn queues(budget: usize) -> PacketSessionQueues {
    let mut queues = PacketSessionQueues::default();
    queues.set_room(budget, 0, usize::MAX);
    queues.set_max_payload(DEFAULT_MAX_PAYLOAD);
    queues
}

/// The two ends of a link with an ordered reliable channel and an unordered unreliable one: the
/// sender flushes into `queues`, and the receiver reads what a test delivers of it.
#[derive(Debug)]
pub(crate) struct LinkedChannels {
    pub(crate) sender: Channels,
    pub(crate) receiver: Channels,
    pub(crate) queues: PacketSessionQueues,
    pub(crate) ordered: NetId,
    pub(crate) unordered: NetId,
    /// The number of the next packet delivered.
    next_number: u64,
}

impl Default for LinkedChannels {
    fn default() -> Self {
        Self::new(ChannelSetup::default(), ChannelSetup::default())
    }
}

impl LinkedChannels {
    /// The ends whose channels take `ordered` and `unordered`, each in its channel's mode.
    pub(crate) fn new(ordered: ChannelSetup, unordered: ChannelSetup) -> Self {
        let ordered = ChannelSetup {
            mode: ChannelMode::OrderedReliable,
            ..ordered
        };
        let unordered = ChannelSetup {
            mode: ChannelMode::UnorderedUnreliable,
            ..unordered
        };
        let ids = [NetId::new(0), NetId::new(1)];
        let [mut sender, mut receiver] = [Channels::default(), Channels::default()];
        sender.add_channel_send::<OrderedChannel>(ordered, ids[0]);
        sender.add_channel_send::<UnorderedChannel>(unordered, ids[1]);
        receiver.add_channel_receive::<OrderedChannel>(ordered, ids[0]);
        receiver.add_channel_receive::<UnorderedChannel>(unordered, ids[1]);
        Self {
            sender,
            receiver,
            queues: queues(usize::MAX),
            ordered: ids[0],
            unordered: ids[1],
            next_number: 0,
        }
    }

    /// Stages `bytes` on `channel` of the sender, at priority 1.
    pub(crate) fn send(&mut self, channel: NetId, bytes: impl Into<Bytes>) {
        self.sender.send(channel, bytes.into(), 1.0);
    }

    /// Flushes the sender at 0 through `gate`, and returns the packets it gave the queues.
    pub(crate) fn flush(&mut self, gate: SendGate) -> Vec<OutgoingPayload> {
        self.sender
            .flush(&mut self.queues, gate, TickInstant::ZERO, Instant::ZERO);
        self.queues.take_sends().collect()
    }

    /// Gives the receiver `packets` as its packet session opens them, each under the next number,
    /// and returns the numbers it accepted.
    pub(crate) fn deliver<'a>(
        &mut self,
        packets: impl IntoIterator<Item = &'a OutgoingPayload>,
    ) -> Result<Vec<PacketNumber>, ReceiveError> {
        for packet in packets {
            self.queues.push_opened(OpenedPayload {
                number: PacketNumber(self.next_number),
                kind: packet.kind,
                payload: BytesMut::from(packet.data()),
            });
            self.next_number += 1;
        }
        self.receiver.receive(&mut self.queues, Instant::ZERO)?;
        Ok(self.queues.take_accepted().collect())
    }

    /// The messages the receiver delivers on `channel`, in its order.
    pub(crate) fn read(&mut self, channel: NetId) -> Vec<Bytes> {
        let receiver = self.receiver.channel_receiver_mut(channel).unwrap();
        core::iter::from_fn(|| receiver.read_message())
            .map(|message| message.bytes)
            .collect()
    }
}
