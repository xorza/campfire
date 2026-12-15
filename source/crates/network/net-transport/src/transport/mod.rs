//! A link's channels on its entity.

use core::time::Duration;

use bevy_ecs::component::Component;
use bevy_ecs::lifecycle::Insert;
use bevy_ecs::observer::On;
use bevy_ecs::system::{Query, Res};
use bytes::Bytes;
use campfire_net_channels::{
    ChannelReceiver, Channels, ChannelsSection, ReceiveError, SendGate, SendRefusal,
};
use campfire_net_core::{Instant, NetId, TickInstant};
use campfire_net_link::{Link, Linked};
use campfire_net_payload::PacketSessionQueues;
use campfire_vitals::SampleWindow;

use crate::channel_registry::OpenedChannel;
use crate::protocol_channel::ProtocolChannel;
use crate::protocol_check::ProtocolCheck;
use crate::protocol_hashes::ProtocolHashes;

/// The [`Channels`] of a link, on its entity, and where its protocol check stands
/// (11-net-stack/layering.md, The channels are a problem crate, and `Transport` the component that
/// wraps them). A system of another layer stages a message and reads a receiver; the channels'
/// session, their flush and the check are the transport's plugin's alone.
#[derive(Component, Debug, Default)]
#[require(Link)]
pub struct Transport {
    channels: Channels,
    /// None until a packet session starts the check, and after the link's reset.
    check: Option<ProtocolCheck>,
}

impl Transport {
    /// Stages a message on the sending channel `channel` for the frame's flush, in the order of
    /// the calls. A message the channel cannot take is dropped from an unreliable channel, and on
    /// a reliable one ends the link, as [`Self::refused`] says; a channel the transport does not
    /// send on is a logic error.
    pub fn send(&mut self, channel: NetId, bytes: Bytes, priority: f32) {
        self.channels.send(channel, bytes, priority);
    }

    /// The receiving channel registered at `channel`.
    pub fn receiver_mut(&mut self, channel: NetId) -> Option<&mut ChannelReceiver> {
        self.channels.channel_receiver_mut(channel)
    }

    /// Each receiving channel the link holds.
    pub fn receivers_mut(&mut self) -> impl Iterator<Item = &mut ChannelReceiver> {
        self.channels.channel_receivers_mut()
    }

    /// The longest the link stays silent, as `Channels::heartbeat` has it.
    pub const fn heartbeat(&self) -> Duration {
        self.channels.heartbeat()
    }

    /// Why a reliable channel refused a message, which ends the link; none while each took its
    /// messages.
    pub const fn refused(&self) -> Option<SendRefusal> {
        self.channels.refused()
    }

    /// Fills `section` with the link's channels' vitals in `window`, as `Channels::take_vitals`
    /// does.
    pub fn take_vitals(&mut self, window: SampleWindow, section: &mut ChannelsSection) {
        self.channels.take_vitals(window, section);
    }

    /// The channels the link sends from: the check's alone while it waits for the peer's hashes
    /// (11-net-stack/transport.md, The protocol check goes first on a reserved channel).
    pub(crate) const fn gate(&self) -> SendGate {
        match self.check {
            Some(ProtocolCheck::Waiting) => SendGate::Only(ProtocolChannel::ID),
            Some(ProtocolCheck::Passed) | None => SendGate::Open,
        }
    }

    /// A new packet session: the channels start their tick again, and the protocol check starts.
    pub(crate) fn on_linked(
        trigger: On<'_, '_, Insert<Linked>>,
        mut query: Query<'_, '_, &mut Self>,
        hashes: Res<'_, ProtocolHashes>,
    ) {
        if let Ok(mut transport) = query.get_mut(trigger.entity) {
            transport.channels.link();
            transport.start_check(&hashes);
        }
    }

    /// Starts the protocol check, on a transport that opened the check's channel and whose packet
    /// session started none: sends this end's hashes, and holds every other channel until the
    /// peer's arrive and match.
    pub(crate) fn start_check(&mut self, hashes: &ProtocolHashes) {
        if self.check.is_some() || !self.channels.sends_on(ProtocolChannel::ID) {
            return;
        }
        let priority = ProtocolChannel::setup().priority;
        self.send(ProtocolChannel::ID, hashes.bytes(), priority);
        self.check = Some(ProtocolCheck::Waiting);
    }

    /// Reads the peer's hashes, if they came: those that match `hashes` pass a check that waits,
    /// which opens every channel, and others come back. A check that comes once the link passed
    /// is read and dropped.
    pub(crate) fn take_check(&mut self, hashes: &ProtocolHashes) -> Option<Bytes> {
        let receiver = self.channels.channel_receiver_mut(ProtocolChannel::ID)?;
        let mut remote = None;
        while let Some(message) = receiver.read_message() {
            remote.get_or_insert(message.bytes);
        }
        if self.check != Some(ProtocolCheck::Waiting) {
            return None;
        }
        let remote = remote?;
        if remote == hashes.bytes() {
            self.check = Some(ProtocolCheck::Passed);
            return None;
        }
        Some(remote)
    }

    /// Adds the sending channel `channel`, unless the transport sends on one there, which keeps
    /// its state.
    pub(crate) fn open_send(&mut self, channel: &OpenedChannel) {
        self.channels
            .open_send(channel.type_id, channel.name, channel.setup, channel.id);
    }

    /// Adds the receiving channel `channel`, as [`Self::open_send`] adds a sending one.
    pub(crate) fn open_receive(&mut self, channel: &OpenedChannel) {
        self.channels.open_receive(
            channel.type_id,
            channel.name,
            channel.setup,
            channel.id,
            channel.reader,
        );
    }

    /// The channels' receive step at `now`, which returns the latest remote instant of a packet
    /// that reached them.
    pub(crate) fn receive(
        &mut self,
        queues: &mut PacketSessionQueues,
        now: Instant,
    ) -> Result<Option<TickInstant>, ReceiveError> {
        self.channels.receive(queues, now)
    }

    /// The channels' send step at `now`, at `at` on the sender's timeline, of the channels the
    /// check opens.
    pub(crate) fn flush(
        &mut self,
        queues: &mut PacketSessionQueues,
        at: TickInstant,
        now: Instant,
    ) {
        self.channels.flush(queues, self.gate(), at, now);
    }

    /// The transport's first state, as a link that disconnected needs: its channels reset, and
    /// no check, which the next packet session makes again.
    pub(crate) fn reset(&mut self) {
        self.channels.reset();
        self.check = None;
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use core::time::Duration;

    use campfire_net_channels::Channels;

    use crate::transport::Transport;

    impl Transport {
        /// The link's channels, whose counters a test or a bench reads.
        pub const fn channels(&self) -> &Channels {
            &self.channels
        }

        /// Sets the longest the transport stays silent, as `Channels::set_heartbeat` has it.
        pub const fn set_heartbeat(&mut self, heartbeat: Duration) {
            self.channels.set_heartbeat(heartbeat);
        }
    }
}

#[cfg(test)]
mod tests;
