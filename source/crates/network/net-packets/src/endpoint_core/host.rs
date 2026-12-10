use core::net::SocketAddr;

use campfire_common::ChannelBinding;
use campfire_net_core::Instant;
use campfire_net_payload::{PacketSessionQueues, UnlinkReason};

use crate::carrier::Carrier;
use crate::endpoint_core::{Carry, EndpointCore, PeerKey};

/// What an endpoint's frame steps ask of its host, which carries each packet session by a carrier
/// `C` of its own: the engine's host by an entity, a test's by a number. The steps are the
/// runtime's, so each host runs the same ones.
pub trait Host<C> {
    /// A packet session opened: the host names what carries it by [`OpenedSession::carry`], and
    /// unlinks that carrier when the carry tells that the packet session ended before it.
    fn linked(&mut self, opened: OpenedSession<'_, C>);

    /// The peer of the packet session `carrier` carries is at `address` now, as its path check
    /// answered there: told once a move, by the frame's first step after it
    /// (11-net-stack/connection.md, A move is not news).
    fn moved(&mut self, carrier: C, address: SocketAddr);

    /// The packet session `carrier` carries ended, or the connect of the host's own carrier
    /// failed.
    fn ended(&mut self, carrier: C, reason: UnlinkReason);

    /// The queues the host and the packet session `carrier` carries hand each other; none once
    /// the host holds no link of it.
    fn queues(&mut self, carrier: C) -> Option<&mut PacketSessionQueues>;
}

/// A packet session the pass opened, as [`Host::linked`] takes it: the host names
/// what carries it, and with that takes what it has.
#[derive(Debug)]
#[must_use = "a packet session with no carrier hands its payloads to no one"]
pub struct OpenedSession<'a, C> {
    pub(super) core: &'a mut EndpointCore<C>,
    pub(super) now: Instant,
    pub(super) key: PeerKey,
    pub(super) address: SocketAddr,
    pub(super) binding: Option<ChannelBinding>,
}

impl<C: Carrier> OpenedSession<'_, C> {
    pub const fn key(&self) -> PeerKey {
        self.key
    }

    /// The peer's address as the packet session opened.
    pub const fn address(&self) -> SocketAddr {
        self.address
    }

    /// The binding of the TLS packet session that made it, if one did.
    pub const fn binding(&self) -> Option<ChannelBinding> {
        self.binding
    }

    /// Records that `carrier` carries the packet session, and hands `queues` what it has, its
    /// room and its largest payload among it, so a link is sized before it is linked. The reason
    /// it ended, when it ended before this, for the host to unlink `carrier` by.
    pub fn carry(self, carrier: C, queues: &mut PacketSessionQueues) -> Option<UnlinkReason> {
        let Self { core, now, key, .. } = self;
        // One that ended before this, which may drain on, is carried no more.
        let carry = core.peer(key).map(|peer| peer.carry);
        debug_assert!(
            !matches!(carry, Some(Carry::Carried(_))),
            "a packet session is carried once"
        );
        let pending = core.peer(key);
        let Some(peer) = pending.filter(|peer| matches!(peer.carry, Carry::Pending)) else {
            return core.ended_uncarried.remove(&key);
        };
        peer.carry = Carry::Carried(carrier);
        peer.packet_session.hand_over(queues, peer.mtu.get(), now);
        None
    }
}
