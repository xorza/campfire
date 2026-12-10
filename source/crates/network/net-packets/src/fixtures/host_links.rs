use core::net::SocketAddr;
use std::collections::BTreeMap;

use campfire_common::ChannelBinding;
use campfire_net_payload::{PacketSessionQueues, PayloadFate, UnlinkReason};

use crate::endpoint_core::host::{Host, OpenedSession};

/// The carrier of a client's one packet session: the host's own.
pub const CLIENT: u32 = 0;

/// A packet session as a plain host holds it: its queues, its binding, whether it linked or ended,
/// and what it opened and learned.
#[derive(Debug, Default)]
pub struct HostLink {
    pub queues: PacketSessionQueues,
    pub binding: Option<ChannelBinding>,
    pub linked: bool,
    pub ended: Option<UnlinkReason>,
    /// Each address the host heard the peer moved to, in order.
    pub moved: Vec<SocketAddr>,
    /// The bytes of each payload the packet session opened, in order.
    pub opened: Vec<Vec<u8>>,
    pub fates: Vec<PayloadFate>,
}

/// A plain host's links, each under the number that carries its packet session: a client's one
/// under [`CLIENT`], and a server's from 1 in the order they linked.
#[derive(Debug)]
pub(crate) struct HostLinks {
    client: bool,
    links: BTreeMap<u32, HostLink>,
    next_carrier: u32,
}

impl HostLinks {
    pub(crate) const fn new(client: bool) -> Self {
        Self {
            client,
            links: BTreeMap::new(),
            next_carrier: CLIENT + 1,
        }
    }

    /// Makes the link of a client's own carrier anew, as its endpoint starts.
    pub(crate) fn start(&mut self) {
        if self.client {
            self.links.insert(CLIENT, HostLink::default());
        }
    }

    pub(crate) fn get(&self, carrier: u32) -> Option<&HostLink> {
        self.links.get(&carrier)
    }

    pub(crate) fn get_mut(&mut self, carrier: u32) -> Option<&mut HostLink> {
        self.links.get_mut(&carrier)
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (u32, &HostLink)> + '_ {
        self.links.iter().map(|(carrier, link)| (*carrier, link))
    }

    /// Accepts each payload a packet session handed its link, and takes each fate, as a frame
    /// does between its two steps.
    pub(crate) fn read(&mut self) {
        for link in self.links.values_mut() {
            while let Some(opened) = link.queues.pop_opened() {
                link.queues.accept(opened.number);
                link.opened.push(opened.payload.freeze().to_vec());
            }
            link.fates.extend(link.queues.fates());
        }
    }
}

impl Host<u32> for HostLinks {
    fn linked(&mut self, opened: OpenedSession<'_, u32>) {
        let carrier = if self.client {
            CLIENT
        } else {
            let carrier = self.next_carrier;
            self.next_carrier += 1;
            carrier
        };
        let link = self.links.entry(carrier).or_default();
        link.binding = opened.binding();
        // A packet session that ended before the frame carried it unlinks the link it just
        // made, which no later news names, as the engine's endpoint does.
        let ended = opened.carry(carrier, &mut link.queues);
        link.linked = ended.is_none();
        link.ended = ended;
    }

    fn moved(&mut self, carrier: u32, address: SocketAddr) {
        if let Some(link) = self.links.get_mut(&carrier) {
            link.moved.push(address);
        }
    }

    fn ended(&mut self, carrier: u32, reason: UnlinkReason) {
        if let Some(link) = self.links.get_mut(&carrier) {
            link.linked = false;
            link.ended = Some(reason);
        }
    }

    fn queues(&mut self, carrier: u32) -> Option<&mut PacketSessionQueues> {
        self.links.get_mut(&carrier).map(|link| &mut link.queues)
    }
}
