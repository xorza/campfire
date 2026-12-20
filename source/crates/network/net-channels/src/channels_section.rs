use std::borrow::Cow;

use campfire_vitals::PeakSummary;
use serde::{Deserialize, Serialize};

/// A link's channels in a window: the packets and bytes each way, the most its send and receive
/// budgets held, and each channel's messages (11-net-stack/transport.md, A link's channels count
/// their messages).
#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelsSection {
    pub sent_packets: u64,
    pub sent_bytes: u64,
    pub received_packets: u64,
    pub received_bytes: u64,
    pub send_budget: PeakSummary,
    pub receive_budget: PeakSummary,
    pub senders: Vec<ChannelSent>,
    pub receivers: Vec<ChannelReceived>,
}

/// Field by field, so the ring's slot a sample is cloned into keeps its buffers.
impl Clone for ChannelsSection {
    fn clone(&self) -> Self {
        Self {
            sent_packets: self.sent_packets,
            sent_bytes: self.sent_bytes,
            received_packets: self.received_packets,
            received_bytes: self.received_bytes,
            send_budget: self.send_budget,
            receive_budget: self.receive_budget,
            senders: self.senders.clone(),
            receivers: self.receivers.clone(),
        }
    }

    fn clone_from(&mut self, source: &Self) {
        self.sent_packets = source.sent_packets;
        self.sent_bytes = source.sent_bytes;
        self.received_packets = source.received_packets;
        self.received_bytes = source.received_bytes;
        self.send_budget = source.send_budget;
        self.receive_budget = source.receive_budget;
        self.senders.clone_from(&source.senders);
        self.receivers.clone_from(&source.receivers);
    }
}

/// What a sending channel gave the packet session in a window: its messages and fragments, their
/// bytes, and those a packet carried again.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelSent {
    /// The channel's type name.
    pub name: Cow<'static, str>,
    pub messages: u64,
    pub bytes: u64,
    pub resent: u64,
}

/// What a receiving channel read from its link's packets in a window: its messages and
/// fragments, their bytes, and the unreliable messages it dropped as its ready list was full.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelReceived {
    /// The channel's type name.
    pub name: Cow<'static, str>,
    pub messages: u64,
    pub bytes: u64,
    pub dropped: u64,
}
