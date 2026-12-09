use core::iter;
use core::net::SocketAddr;
use core::num::NonZeroUsize;
use core::task::Waker;
use core::time::Duration;
use std::sync::{Arc, Mutex};

use bevy_platform::collections::HashMap;
use campfire_net_bytes::ByteArena;
use campfire_net_emulator::EmulatedIo;
use campfire_net_payload::DEFAULT_MTU;

use crate::datagram_arena::datagram_arena;
use crate::datagram_io::{Datagram, DatagramIo, IoHandle, Outbound};
use crate::io_failed::IoFailed;
use crate::signal::Signal;

/// The MTU of a wire whose model names none.
const MTU: NonZeroUsize = NonZeroUsize::new(DEFAULT_MTU).unwrap();

/// The emulated network's wires an endpoint's pass holds: a client's one, a server's one for each
/// client, each found by its peer's address (11-net-stack/layering.md, The emulated wires and
/// `net-udp`'s emulated server and client are production).
#[derive(Debug)]
pub struct EmulatedWires {
    ends: Vec<EmulatedIo>,
    /// The index in `ends` of each wire by its peer's address.
    by_peer: HashMap<SocketAddr, usize>,
    /// What each datagram the wires deliver is copied into, as a socket reads into its own
    /// buffers: the wire's bytes share their allocation with the sender's.
    arena: ByteArena,
    handle: EmulatedWiresHandle,
    local: SocketAddr,
}

/// What a host holds of its endpoint's wires: it adds a server's wire for each client, and wakes
/// the pass.
#[derive(Debug, Clone, Default)]
pub struct EmulatedWiresHandle {
    /// The wires the host added and the pass has not taken, one for each client at most: each
    /// read takes them all.
    added: Arc<Mutex<Vec<EmulatedIo>>>,
    signal: Arc<Signal>,
}

impl EmulatedWiresHandle {
    /// Gives the pass `wire`, which it reads and sends on from its next read.
    pub fn add(&self, wire: EmulatedIo) {
        self.added
            .lock()
            .expect("no thread panics holding the added wires")
            .push(wire);
        self.signal.raise();
    }
}

impl IoHandle for EmulatedWiresHandle {
    fn wake(&self) {
        self.signal.raise();
    }
}

impl EmulatedWires {
    /// The wires of a server, which takes each client's by its handle's
    /// [`add`](EmulatedWiresHandle::add).
    pub fn server() -> Self {
        Self {
            ends: Vec::new(),
            by_peer: HashMap::default(),
            arena: datagram_arena(DEFAULT_MTU),
            handle: EmulatedWiresHandle::default(),
            local: EmulatedIo::SERVER_ADDR,
        }
    }

    /// The wires of a client, its one `wire`.
    pub fn client(wire: EmulatedIo) -> Self {
        let mut wires = Self {
            local: wire.client_address(),
            ..Self::server()
        };
        wires.take(wire);
        wires
    }

    /// Takes `wire`, whose packets to this end wake the pass.
    fn take(&mut self, wire: EmulatedIo) {
        wire.set_waker(Waker::from(Arc::clone(&self.handle.signal)));
        self.by_peer.insert(wire.remote_address(), self.ends.len());
        self.ends.push(wire);
    }
}

impl DatagramIo for EmulatedWires {
    type Handle = EmulatedWiresHandle;

    fn handle(&self) -> EmulatedWiresHandle {
        self.handle.clone()
    }

    /// Takes the wires the host added, then reads every wire under one hold of the network.
    fn receive(&mut self, out: &mut Vec<Datagram>, max: usize) -> Result<(), IoFailed> {
        let added = core::mem::take(
            &mut *self
                .handle
                .added
                .lock()
                .expect("no thread panics holding the added wires"),
        );
        for wire in added {
            self.take(wire);
        }
        if let Some(first) = self.ends.first() {
            let arena = &mut self.arena;
            first.network().receive_ends(&self.ends, max, |end, bytes| {
                out.push(Datagram {
                    local: None,
                    from: end.remote_address(),
                    payload: arena.copy(&bytes),
                });
            });
        }
        Ok(())
    }

    /// Puts each run of datagrams to one peer on its wire under one hold of the network.
    fn send(&mut self, outbound: &mut Vec<Outbound>) {
        let mut outbound = outbound.drain(..).peekable();
        while let Some(Outbound { to, datagram, .. }) = outbound.next() {
            let run = iter::once(datagram).chain(iter::from_fn(|| {
                outbound
                    .next_if(|next| next.to == to)
                    .map(|next| next.datagram)
            }));
            match self.by_peer.get(&to) {
                Some(&index) => self.ends[index].send(run),
                None => run.for_each(drop),
            }
        }
    }

    fn wait(&mut self, timeout: Option<Duration>) {
        let due = self
            .ends
            .first()
            .and_then(|first| first.network().until_due_ends(&self.ends));
        let timeout = match (timeout, due) {
            (Some(timeout), Some(due)) => Some(timeout.min(due)),
            (timeout, due) => timeout.or(due),
        };
        self.handle.signal.wait(timeout);
    }

    fn local_address(&self) -> SocketAddr {
        self.local
    }

    fn mtu(&self, peer: SocketAddr) -> NonZeroUsize {
        self.by_peer
            .get(&peer)
            .and_then(|&index| self.ends[index].mtu())
            .map_or(MTU, |mtu| {
                NonZeroUsize::new(mtu).expect("an emulated link's MTU is above 0")
            })
    }
}
