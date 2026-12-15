//! The channels of one link.

use core::time::Duration;

use bytes::Bytes;
use campfire_net_core::Instant;
use campfire_net_core::{NetId, TickInstant};
use campfire_net_payload::PacketSessionQueues;
use campfire_vitals::SampleWindow;

use crate::channel::Channel;
use crate::channel_reader::ChannelReader;
use crate::channel_receiver::ChannelReceiver;
use crate::channel_setup::ChannelSetup;
use crate::channel_type_id::ChannelTypeId;
use crate::channels::receive_side::ReceiveSide;
use crate::channels::send_side::SendSide;
use crate::channels_section::ChannelsSection;
use crate::error::{ReceiveError, SendRefusal};
use crate::receive_budget::DEFAULT_RECEIVE_BUDGET;
use crate::send_gate::SendGate;

mod receive_side;
mod send_side;

/// The channels of one link and their two packet steps: [`Self::receive`] reads what the link's
/// packet session opened into the channels, and [`Self::flush`] packs the channels' messages into
/// the packet session's budget.
#[derive(Debug)]
pub struct Channels {
    pub(crate) send: SendSide,
    pub(crate) receive: ReceiveSide,
}

impl Default for Channels {
    fn default() -> Self {
        Self {
            send: SendSide::new(Self::DEFAULT_HEARTBEAT),
            receive: ReceiveSide::default(),
        }
    }
}

impl Channels {
    /// The default [`Self::set_heartbeat`]: 100 ms, the interval the ping messages kept before
    /// the packet session gave the RTT.
    pub const DEFAULT_HEARTBEAT: Duration = Duration::from_millis(100);

    /// The bytes a link's channels may hold for messages they can not deliver yet
    /// (11-net-stack/transport.md, Each link's `Channels` has one receive budget).
    pub const RECEIVE_BUDGET: usize = DEFAULT_RECEIVE_BUDGET;

    /// Sets the longest the transport stays silent; see [`Self::set_heartbeat`].
    #[must_use]
    pub const fn with_heartbeat(mut self, heartbeat: Duration) -> Self {
        self.set_heartbeat(heartbeat);
        self
    }

    /// The longest the transport stays silent: the most a live peer's packets lie apart.
    pub const fn heartbeat(&self) -> Duration {
        self.send.heartbeat.interval
    }

    /// Sets the longest the transport stays silent: a flush with no message that comes `heartbeat`
    /// or more after the last packet sends a packet of its tick alone. The peer's timeline reads
    /// the tick of each packet, and the link's RTT samples come from its ACK, so an idle peer would
    /// give neither (11-net-stack/transport.md, An idle transport sends its tick).
    pub const fn set_heartbeat(&mut self, heartbeat: Duration) {
        self.send.heartbeat.interval = heartbeat;
    }

    /// A new packet session, whose tick has no reference yet.
    pub const fn link(&mut self) {
        self.send.link();
        self.receive.link();
    }

    /// The receiving channel registered for `channel_id`.
    pub fn channel_receiver_mut(&mut self, channel_id: NetId) -> Option<&mut ChannelReceiver> {
        self.receive.receivers.get_mut(channel_id)
    }

    /// Mutably iterates over the registered receiving channels.
    pub fn channel_receivers_mut(&mut self) -> impl Iterator<Item = &mut ChannelReceiver> {
        self.receive.receivers.iter_mut()
    }

    /// Adds the sending channel of `C` at `channel_id`, unless the transport sends on one there.
    pub fn add_channel_send<C: Channel>(&mut self, setup: ChannelSetup, channel_id: NetId) {
        self.open_send(
            ChannelTypeId::of::<C>(),
            core::any::type_name::<C>(),
            setup,
            channel_id,
        );
    }

    /// Adds the receiving channel of `C` at `channel_id`, unless the transport receives on one
    /// there.
    pub fn add_channel_receive<C: Channel>(&mut self, setup: ChannelSetup, channel_id: NetId) {
        self.open_receive(
            ChannelTypeId::of::<C>(),
            core::any::type_name::<C>(),
            setup,
            channel_id,
            ChannelReader::Messages,
        );
    }

    /// Whether the transport sends on the channel at `channel_id`.
    pub fn sends_on(&self, channel_id: NetId) -> bool {
        self.send.senders.get(channel_id).is_some()
    }

    /// Adds the sending channel `channel`, of the type named `name`, at `channel_id`, unless the
    /// transport sends on one there, which keeps its state.
    pub fn open_send(
        &mut self,
        channel: ChannelTypeId,
        name: &'static str,
        setup: ChannelSetup,
        channel_id: NetId,
    ) {
        self.send.open(channel, name, &setup, channel_id);
    }

    /// Adds the receiving channel `channel`, as [`Self::open_send`] adds a sending one.
    pub fn open_receive(
        &mut self,
        channel: ChannelTypeId,
        name: &'static str,
        setup: ChannelSetup,
        channel_id: NetId,
        reader: ChannelReader,
    ) {
        if self.receive.receivers.get(channel_id).is_none() {
            let receiver = ChannelReceiver::new(channel, name, &setup, reader);
            self.receive.receivers.insert(channel_id, receiver);
        }
    }

    /// Stages a message on the sending channel `channel_id` for the next flush, which buffers it
    /// in its channel and splits it by the size the link's packets carry then.
    ///
    /// A message the channel cannot take, above its `max_message_len` or past the link's send
    /// budget, is dropped from an unreliable channel, whose messages may go missing; on a reliable
    /// channel it ends the link, which then sends nothing more, as its peer would hold a stream
    /// with a hole: `refused` says why, and the transport unlinks
    /// (11-net-stack/transport.md, A link's queued bytes have a budget). A channel the transport
    /// does not send on is a logic error.
    pub fn send(&mut self, channel_id: NetId, bytes: Bytes, priority: f32) {
        self.send.stage(channel_id, bytes, priority);
    }

    /// Why a reliable channel refused a message, which ends the link; none while each took its
    /// messages.
    pub const fn refused(&self) -> Option<SendRefusal> {
        self.send.refused()
    }

    /// The receive step at `now`: the senders' timers advance, each packet the packet session
    /// opened reaches its channels, the packet session accepts each one that did, and each sender
    /// learns the fate of each packet that carried its reliable messages. It returns the latest
    /// remote instant of a packet that reached its channels, if one did. A packet that breaks the
    /// protocol ends the reading, and its error comes back once the fates are taken.
    pub fn receive(
        &mut self,
        queues: &mut PacketSessionQueues,
        now: Instant,
    ) -> Result<Option<TickInstant>, ReceiveError> {
        self.send.update(now);
        let read = self.receive.read(queues, now);
        self.send.settle(queues.fates());
        read
    }

    /// The send step at `now`, at `at` on the sender's timeline: each staged message enters its
    /// channel, and packets of the channels `gate` opens go to the packet session while its budget
    /// lasts; a channel the gate shuts keeps its messages for a later flush, unreliable ones too.
    /// A flush that sends nothing past the heartbeat sends the instant alone. A packet session
    /// that handed over nothing yet takes nothing, nor does a link a reliable channel's refusal
    /// ends.
    pub fn flush(
        &mut self,
        queues: &mut PacketSessionQueues,
        gate: SendGate,
        at: TickInstant,
        now: Instant,
    ) {
        self.send.flush(queues, gate, at, now);
    }

    /// Fills `section` with the channels' vitals in `window`, keeping its buffers.
    pub fn take_vitals(&mut self, window: SampleWindow, section: &mut ChannelsSection) {
        let send = &mut self.send;
        let receive = &mut self.receive;
        section.sent_packets = send.sent_packets.take(window);
        section.sent_bytes = send.sent_bytes.take(window);
        section.received_packets = receive.received_packets.take(window);
        section.received_bytes = receive.received_bytes.take(window);
        let queued = u64::try_from(send.queued).expect("a queue's bytes fit 64 bits");
        section.send_budget = send.queued_peak.take(window, queued);
        section.receive_budget = receive.budget.take_peak(window);
        section.senders.clear();
        (section.senders).extend(
            send.senders
                .iter_mut()
                .map(|sender| sender.take_vitals(window)),
        );
        section.receivers.clear();
        (section.receivers)
            .extend((receive.receivers.iter_mut()).map(|receiver| receiver.take_vitals(window)));
    }

    /// Resets the channels to their first state, as a link that disconnected needs.
    pub fn reset(&mut self) {
        self.send.reset();
        self.receive.reset();
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use bytes::Bytes;

    use crate::channel_receiver::ChannelReceiver;
    use crate::channel_sender::ChannelSender;
    use crate::channel_type_id::ChannelTypeId;
    use crate::channels::Channels;
    use crate::message_id::MessageId;
    use core::ops::{Add, Sub};

    /// A reading of one channel's counts on a [`Channels`].
    ///
    /// The byte fields count message payload bytes (for a fragment, the fragment's bytes); every
    /// field accumulates over the channel's life, so a bench subtracts two readings.
    #[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
    pub struct ChannelCounts {
        /// Bytes of the channel's messages in packets given to the packet session.
        pub sent_bytes: u64,
        /// The channel's messages and fragments in packets given to the packet session.
        pub sent_messages: u64,
        /// Bytes of the channel's messages parsed from received packets.
        pub received_bytes: u64,
    }

    impl Add for ChannelCounts {
        type Output = Self;

        fn add(self, rhs: Self) -> Self {
            Self {
                sent_bytes: self.sent_bytes + rhs.sent_bytes,
                sent_messages: self.sent_messages + rhs.sent_messages,
                received_bytes: self.received_bytes + rhs.received_bytes,
            }
        }
    }

    impl Sub for ChannelCounts {
        type Output = Self;

        fn sub(self, base: Self) -> Self {
            Self {
                sent_bytes: self.sent_bytes - base.sent_bytes,
                sent_messages: self.sent_messages - base.sent_messages,
                received_bytes: self.received_bytes - base.received_bytes,
            }
        }
    }

    /// What a [`Channels`] still waits for.
    ///
    /// Once a healed network has delivered everything owed, no fragmented message is partial and
    /// only the last frame's packets wait for their fates.
    #[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
    pub struct TransportBacklog {
        /// Fragmented messages with some fragments still missing, over every channel.
        pub partial_fragments: usize,
        /// Packets whose reliable messages wait for the packet's fate.
        pub tracked_packet_acks: usize,
    }

    /// A reading of a link's channels' counts.
    ///
    /// Every field is accumulated over the channels' life, so a bench subtracts two readings.
    #[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
    pub struct TransportCounts {
        /// Bytes of the packets given to the packet session.
        pub sent_bytes: u64,
        /// Packets given to the packet session.
        pub sent_packets: u64,
        /// Messages and fragments that a packet given to the packet session carried again.
        pub resent_messages: u64,
        /// Bytes of the packets the packet session opened.
        pub received_bytes: u64,
    }

    impl Add for TransportCounts {
        type Output = Self;

        fn add(self, rhs: Self) -> Self {
            Self {
                sent_bytes: self.sent_bytes + rhs.sent_bytes,
                sent_packets: self.sent_packets + rhs.sent_packets,
                resent_messages: self.resent_messages + rhs.resent_messages,
                received_bytes: self.received_bytes + rhs.received_bytes,
            }
        }
    }

    impl Sub for TransportCounts {
        type Output = Self;

        fn sub(self, base: Self) -> Self {
            Self {
                sent_bytes: self.sent_bytes - base.sent_bytes,
                sent_packets: self.sent_packets - base.sent_packets,
                resent_messages: self.resent_messages - base.resent_messages,
                received_bytes: self.received_bytes - base.received_bytes,
            }
        }
    }

    impl Channels {
        /// The most a peer can make the channels hold, which their registry states for every
        /// link (11-net-stack/transport.md, A link holds its budget and one partial for each
        /// ordered channel at most).
        pub fn held_max(&self) -> usize {
            self.receive.held_max()
        }

        /// The sending channel `channel`.
        pub(crate) fn sender(&self, channel: ChannelTypeId) -> Option<&ChannelSender> {
            self.send
                .senders
                .iter()
                .find(|sender| sender.channel_type_id() == channel)
        }

        /// Each reliable message not acknowledged yet, by its channel.
        pub fn pending_reliable(&self) -> Vec<(ChannelTypeId, MessageId)> {
            self.send
                .senders
                .iter()
                .flat_map(|sender| {
                    let channel = sender.channel_type_id();
                    sender
                        .pending_reliable()
                        .into_iter()
                        .map(move |message| (channel, message))
                })
                .collect()
        }

        /// The bytes of each message staged for the next flush, in the order of the calls.
        pub fn staged(&self) -> impl Iterator<Item = &Bytes> {
            self.send.staged.iter().map(|message| &message.bytes)
        }

        /// What the transport still waits for.
        pub fn backlog(&self) -> TransportBacklog {
            TransportBacklog {
                partial_fragments: self
                    .receive
                    .receivers
                    .iter()
                    .map(ChannelReceiver::partial_fragments)
                    .sum(),
                tracked_packet_acks: self.send.sent.with_messages(),
            }
        }

        /// The transport's counts, accumulated over its life.
        pub fn counts(&self) -> TransportCounts {
            TransportCounts {
                sent_bytes: self.send.sent_bytes.total(),
                sent_packets: self.send.sent_packets.total(),
                resent_messages: (self.send.senders.iter())
                    .map(|sender| sender.resent.total())
                    .sum(),
                received_bytes: self.receive.received_bytes.total(),
            }
        }

        /// The counts of `channel`, zero when the transport lacks a side of it.
        pub fn channel_counts(&self, channel: ChannelTypeId) -> ChannelCounts {
            ChannelCounts {
                sent_bytes: self
                    .sender(channel)
                    .map_or(0, |sender| sender.sent_bytes.total()),
                sent_messages: self
                    .sender(channel)
                    .map_or(0, |sender| sender.sent_messages.total()),
                received_bytes: self
                    .receive
                    .receivers
                    .iter()
                    .find(|receiver| receiver.channel_type_id() == channel)
                    .map_or(0, |receiver| receiver.received_bytes.total()),
            }
        }
    }
}

#[cfg(test)]
mod tests;
