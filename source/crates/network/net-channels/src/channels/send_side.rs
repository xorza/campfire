use core::time::Duration;

use bytes::Bytes;
use campfire_net_core::{Instant, NetId, NetTick, TickInstant};
use campfire_net_payload::{PacketSessionQueues, PayloadFate, PayloadToken};
use campfire_vitals::{Counter, Peak};
use tracing::{debug, trace};

use crate::candidate_order::CandidateOrder;
use crate::channel_sender::{ChannelSender, SendFlushOutcome};
use crate::channel_setup::ChannelSetup;
use crate::channel_slots::ChannelSlots;
use crate::channel_type_id::ChannelTypeId;
use crate::error::SendRefusal;
use crate::packet;
use crate::packet::{MAX_FRAGMENTS, Packet};
use crate::packet_builder::{CandidateCursor, PacketBuilder, PacketSource};
use crate::queued_message::QueuedMessage;
use crate::send_budget::SEND_BUDGET;
use crate::send_gate::SendGate;
use crate::tick_encoder::TickEncoder;
use crate::unsettled_packets::{SentMessage, UnsettledPackets};

/// A message that [`SendSide::stage`] staged for the next send (11-net-stack/transport.md, A
/// link's `Channels` queue its sends in a `Vec`, in the `Transport` component).
#[derive(Debug)]
pub(crate) struct StagedMessage {
    pub(crate) channel_id: NetId,
    pub(crate) bytes: Bytes,
    pub(crate) priority: f32,
}

/// The longest a link stays silent: a flush with no message that comes its interval or more
/// after the last packet sends a packet of its tick alone (11-net-stack/transport.md, An idle
/// transport sends its tick).
#[derive(Debug)]
pub(crate) struct Heartbeat {
    pub(crate) interval: Duration,
    /// When the link last gave its packet session a packet.
    last_sent: Option<Instant>,
}

impl Heartbeat {
    const fn new(interval: Duration) -> Self {
        Self {
            interval,
            last_sent: None,
        }
    }

    /// Whether a flush at `now` that sent nothing sends a packet of its tick alone.
    fn is_due(&self, now: Instant) -> bool {
        self.last_sent
            .is_none_or(|last| now.saturating_duration_since(last) >= self.interval)
    }
}

/// What a link's channels send: the messages staged and queued, the packing of each flush, and
/// the fate of each packet a flush gave the packet session.
#[derive(Debug)]
pub(crate) struct SendSide {
    /// Messages staged for the next send, in staging order: where a message waits whole until
    /// the flush knows the packet's room.
    pub(crate) staged: Vec<StagedMessage>,
    pub(crate) senders: ChannelSlots<ChannelSender>,
    /// The order of the due messages of every channel of this link.
    candidate_order: CandidateOrder,
    /// The packet builder every channel of this link shares.
    packet_builder: PacketBuilder,
    /// The token of the next packet the link sends, which names it in its fate.
    next_token: u64,
    /// The packets in flight: the tick of each, and its reliable messages, so that a sender learns
    /// each one's fate. The packet session reports each packet's fate once, so an entry lives until
    /// its packet is delivered or lost.
    pub(crate) sent: UnsettledPackets,
    /// Writes each packet's tick, short once the peer surely reads it whole.
    pub(crate) tick_encoder: TickEncoder,
    pub(crate) heartbeat: Heartbeat,
    /// Why a reliable channel refused a message, after which the link sends nothing more and its
    /// transport ends it, as its peer would hold a stream with a hole.
    refused: Option<SendRefusal>,
    /// What the link queues against its send budget: the cost of each staged message, and what
    /// each sender holds. A total kept as they change, so a send sums no channel.
    pub(crate) queued: usize,
    /// When the senders' timers last advanced.
    updated: Option<Instant>,
    /// The most `queued` reached, against the send budget.
    pub(crate) queued_peak: Peak,
    /// Packets given to the packet session.
    pub(crate) sent_packets: Counter,
    /// Their bytes.
    pub(crate) sent_bytes: Counter,
}

impl SendSide {
    pub(crate) fn new(heartbeat: Duration) -> Self {
        Self {
            staged: Vec::new(),
            senders: ChannelSlots::default(),
            candidate_order: CandidateOrder::default(),
            packet_builder: PacketBuilder::default(),
            next_token: 0,
            sent: UnsettledPackets::default(),
            tick_encoder: TickEncoder::default(),
            heartbeat: Heartbeat::new(heartbeat),
            refused: None,
            queued: 0,
            updated: None,
            queued_peak: Peak::new(
                u64::try_from(SEND_BUDGET).expect("the send budget fits 64 bits"),
            ),
            sent_packets: Counter::default(),
            sent_bytes: Counter::default(),
        }
    }

    pub(crate) const fn refused(&self) -> Option<SendRefusal> {
        self.refused
    }

    /// Adds the sending channel `channel`, of the type named `name`, at `channel_id`, unless the
    /// link sends on one there, which keeps its state.
    pub(crate) fn open(
        &mut self,
        channel: ChannelTypeId,
        name: &'static str,
        setup: &ChannelSetup,
        channel_id: NetId,
    ) {
        if self.senders.get(channel_id).is_none() {
            let sender = ChannelSender::new(channel, channel_id, name, setup);
            self.senders.insert(channel_id, sender);
        }
    }

    /// Stages `bytes` on the sending channel `channel_id` for the next flush, or refuses them:
    /// an unreliable channel drops the message, and a reliable one ends the link.
    pub(crate) fn stage(&mut self, channel_id: NetId, bytes: Bytes, priority: f32) {
        let sender = self.senders.get_mut(channel_id).unwrap_or_else(|| {
            panic!("a message goes on a channel its transport sends on, not {channel_id:?}")
        });
        let len = bytes.len();
        let max_len = sender.max_message_len();
        let cost = QueuedMessage::cost_of(len);
        let refusal = if len > max_len {
            SendRefusal::MessageTooLarge { len, max_len }
        } else if self.queued + cost > SEND_BUDGET {
            SendRefusal::Backlogged {
                len,
                queued: self.queued,
            }
        } else if let Err(full) = sender.stage() {
            full
        } else {
            self.queued += cost;
            self.record_queued();
            self.staged.push(StagedMessage {
                channel_id,
                bytes,
                priority,
            });
            return;
        };
        if sender.is_reliable() {
            self.refused.get_or_insert(refusal);
        } else {
            debug!(?refusal, ?channel_id, "dropped an unreliable message");
        }
    }

    /// Advances the senders' timers to `now`, by the time since the last advance.
    pub(crate) fn update(&mut self, now: Instant) {
        let delta = self.updated.map_or(Duration::ZERO, |updated| {
            now.saturating_duration_since(updated)
        });
        self.updated = Some(now);
        for sender in self.senders.iter_mut() {
            sender.update(delta);
        }
    }

    /// Tells each sender the fate of each packet that carried its reliable messages, and the
    /// tick's encoder each delivery.
    pub(crate) fn settle(&mut self, fates: impl Iterator<Item = PayloadFate>) {
        for fate in fates {
            let (token, delivered) = match fate {
                PayloadFate::Delivered(token) => (token, true),
                PayloadFate::Lost(token) => (token, false),
            };
            trace!(
                target: "campfire_net_debug::transport",
                kind = "packet_fate",
                ?token,
                delivered,
                "transport packet fate"
            );
            let Some(packet) = self.sent.take(token) else {
                continue;
            };
            if delivered {
                self.tick_encoder.on_delivered(packet.tick);
            }
            for SentMessage { channel_id, key } in self.sent.messages(&packet) {
                let sender = self.senders.get_mut(channel_id);
                debug_assert!(
                    sender.is_some(),
                    "a fate is tracked only for a message a sender of this transport sent"
                );
                let Some(sender) = sender else {
                    continue;
                };
                if !delivered {
                    sender.receive_loss(key);
                    continue;
                }
                let queued = sender.queued();
                if sender.receive_ack(key) {
                    trace!(
                        "Acked message: channel={:?},message_ack={:?}",
                        sender.name(),
                        key
                    );
                }
                self.queued -= queued - sender.queued();
            }
        }
        self.sent.release();
    }

    /// The send step at `now`, at `at` on the sender's timeline: each staged message enters its
    /// channel, split by the size the packet session's largest payload gives, and packets of the
    /// channels `gate` opens go to the packet session while its budget lasts; a flush that sends
    /// nothing past the heartbeat sends the instant alone. A packet session that handed over
    /// nothing yet takes nothing, nor does a link a reliable channel's refusal ends.
    pub(crate) fn flush(
        &mut self,
        queues: &mut PacketSessionQueues,
        gate: SendGate,
        at: TickInstant,
        now: Instant,
    ) {
        if self.refused.is_some() {
            return;
        }
        // A link whose packet session has not handed over yet takes nothing: the staged messages
        // wait for the next frame.
        let max_payload = queues.max_payload();
        if max_payload == 0 {
            return;
        }
        let tick = at.tick();
        self.packet_builder.begin_send(max_payload);
        self.buffer_staged(packet::fragment_len(max_payload), tick);

        // Collect candidates while each channel keeps its pending queues.
        self.candidate_order.clear();
        {
            let candidates = self.candidate_order.candidates_mut();
            self.senders
                .iter_mut()
                .filter(|channel| gate.sends(channel.channel_id))
                .for_each(|channel| channel.collect_send_candidates(candidates));
        }
        self.candidate_order.prioritize();

        let encoded_tick = self.tick_encoder.encode(at);
        let mut candidate_cursor = CandidateCursor::default();
        let mut sent_bytes: usize = 0;
        let mut flush_outcome = SendFlushOutcome::Complete;
        loop {
            let source = PacketSource {
                tick: encoded_tick,
                candidates: self.candidate_order.candidates(),
                messages: &self.senders,
                max_payload,
            };
            let Some(mut packet) = self
                .packet_builder
                .build_next_packet(&source, &mut candidate_cursor)
            else {
                break;
            };
            let packet_len = packet.len();
            if packet_len > queues.budget() {
                // Staging has no channel side effects. Reliable messages are retained; each
                // unreliable channel applies its retry-unsent policy when this flush
                // finishes. Later candidates are not higher priority than this packet.
                flush_outcome = SendFlushOutcome::BudgetLimited;
                self.packet_builder.recycle_packet(packet);
                break;
            }
            // The packet session's queue is the transactional boundary: the channels' send state,
            // the fate tracking and the counts change only past this point.
            sent_bytes += packet_len;
            let token = self.hand_over(queues, &mut packet, tick);
            trace!(
                target: "campfire_net_debug::transport",
                kind = "packet_send",
                ?token,
                local_tick = tick.get(),
                bytes = packet_len,
                messages = packet.messages.len(),
                "sending transport packet"
            );
            for packet_message in &packet.messages {
                let commit = packet_message.commit;
                let sender = self
                    .senders
                    .get_mut(commit.channel_id)
                    .expect("staged candidate channel must remain registered during flush");
                sender.commit_send(commit.key, packet_message.len);
                if sender.watches_acks() {
                    self.sent.push_message(SentMessage {
                        channel_id: commit.channel_id,
                        key: commit.key,
                    });
                }
            }
            self.packet_builder.recycle_packet(packet);
        }
        if sent_bytes == 0 && self.heartbeat.is_due(now) {
            let mut packet = self.packet_builder.build_tick_packet(encoded_tick);
            if packet.len() <= queues.budget() {
                sent_bytes = packet.len();
                let token = self.hand_over(queues, &mut packet, tick);
                trace!(
                    ?token,
                    local_tick = tick.get(),
                    "sending a heartbeat of the tick"
                );
            }
            self.packet_builder.recycle_packet(packet);
        }
        if sent_bytes > 0 {
            self.tick_encoder.on_sent(tick);
            self.heartbeat.last_sent = Some(now);
            trace!(
                target: "campfire_net_debug::transport",
                kind = "send_flush",
                local_tick = tick.get(),
                sent_bytes,
                "flushed transport packets to the packet session"
            );
        }
        for sender in self
            .senders
            .iter_mut()
            .filter(|channel| gate.sends(channel.channel_id))
        {
            let queued = sender.queued();
            sender.end_send(flush_outcome);
            self.queued -= queued - sender.queued();
        }
        self.candidate_order.clear();
        self.sent_bytes
            .add(u64::try_from(sent_bytes).expect("a flush's bytes fit 64 bits"));
        debug_assert_eq!(
            self.queued,
            self.senders
                .iter()
                .map(ChannelSender::queued)
                .sum::<usize>(),
            "the link's total is its senders' once nothing is staged"
        );
    }

    /// Moves each staged message into its channel, which splits one longer than `fragment_len`.
    fn buffer_staged(&mut self, fragment_len: usize, tick: NetTick) {
        // Taken out while each message enters its channel, and put back with its capacity.
        let mut staged = core::mem::take(&mut self.staged);
        #[expect(clippy::iter_with_drain, reason = "the drained list is put back")]
        for StagedMessage {
            channel_id,
            bytes,
            priority,
        } in staged.drain(..)
        {
            let sender = self
                .senders
                .get_mut(channel_id)
                .expect("a staged message's channel is one this transport sends on");
            // In every build: a larger message would split into fragments the wire's count can
            // not name (11-net-stack/transport.md, Each channel has a maximum message size).
            assert!(
                sender.max_message_len() <= MAX_FRAGMENTS * fragment_len,
                "a channel's {}-byte message passes {MAX_FRAGMENTS} fragments of {fragment_len}",
                sender.max_message_len()
            );
            trace!(
                target: "campfire_net_debug::transport",
                kind = "channel_send_buffer",
                tick = ?tick,
                tick_id = u64::from(tick.get()),
                channel = %sender.name(),
                bytes = bytes.len(),
                priority = priority,
                "buffered channel message for transport send"
            );
            self.queued -= QueuedMessage::cost_of(bytes.len());
            // A sequenced channel's newer message drops older ones, so its total may shrink.
            self.queued -= sender.queued();
            sender.buffer_send(bytes, priority, fragment_len);
            self.queued += sender.queued();
        }
        self.staged = staged;
        self.record_queued();
    }

    /// Records what the link queues now in its peak.
    fn record_queued(&mut self) {
        self.queued_peak
            .record(u64::try_from(self.queued).expect("a queue's bytes fit 64 bits"));
    }

    /// Gives `packet` to the packet session under the next token, and records it for its fate.
    fn hand_over(
        &mut self,
        queues: &mut PacketSessionQueues,
        packet: &mut Packet,
        tick: NetTick,
    ) -> PayloadToken {
        let token = PayloadToken(self.next_token);
        self.next_token += 1;
        queues.send(token, packet.kind.into(), packet.take_send_payload());
        self.sent.push(token, tick);
        self.sent_packets.add(1);
        token
    }

    /// A new packet session, whose tick has no reference yet.
    pub(crate) const fn link(&mut self) {
        self.tick_encoder.reset();
    }

    /// Drops every message, staged, queued and in flight, as a link that disconnected needs; a
    /// fate of a packet from before finds nothing, as the tokens go on.
    pub(crate) fn reset(&mut self) {
        self.senders.iter_mut().for_each(ChannelSender::reset);
        self.candidate_order.clear();
        self.tick_encoder.reset();
        self.heartbeat.last_sent = None;
        self.sent.clear();
        self.staged.clear();
        self.refused = None;
        self.queued = 0;
        self.updated = None;
    }
}
