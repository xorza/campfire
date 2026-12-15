//! An endpoint as its host and its pass share it: its core behind one mutex, which the host's
//! frame steps and the pass's holds lock, and the handle of its IO, which the pass alone owns
//! (11-net-stack/packet-session.md, One endpoint core and one pass for each IO).

use std::sync::{Arc, MutexGuard};

use bevy_platform::time::Instant as OsInstant;
use campfire_net_core::Instant;
use campfire_net_emulator::LinkConditioner;
use campfire_net_payload::AppCode;

use crate::carrier::Carrier;
use crate::close_packet_session::ClosePacketSession;
use crate::datagram_io::{Datagram, DatagramIo, IoHandle, Outbound};
use crate::endpoint_core::host::Host;
use crate::endpoint_core::{EndpointCore, HOLD_BATCH, HoldRest, PeerKey};
use crate::endpoint_pieces::EndpointPieces;
use crate::endpoint_vitals_reader::EndpointVitalsReader;
use crate::shared_core::SharedCore;
use crate::signal::Signal;

/// An endpoint's core and its IO's handle, which a host locks for its frame steps and a pass for
/// its holds; the carrier `C` names what carries each packet session for the host.
#[derive(Debug)]
pub struct EndpointRuntime<Io: DatagramIo, C> {
    core: Arc<SharedCore<C>>,
    io: Io::Handle,
    client: bool,
}

/// What one pass owns: the IO, the batches each hold reuses, and what its last hold left for its
/// next. Whoever runs the pass holds it, the frame on a driven clock and the IO thread on the
/// OS's (11-net-stack/packet-session.md, The pass owns the IO).
#[derive(Debug)]
pub struct IoPass<Io> {
    io: Io,
    datagrams: Vec<Datagram>,
    outbound: Vec<Outbound>,
    rest: HoldRest,
}

impl<Io: DatagramIo, C: Carrier> EndpointRuntime<Io, C> {
    /// The endpoint of `pieces`, and the pass that drives its IO.
    pub fn new(pieces: EndpointPieces<Io>) -> (Self, IoPass<Io>) {
        let EndpointPieces { io, side, setup } = pieces;
        let conditioner = setup.conditioner.map(LinkConditioner::new);
        let core = EndpointCore::new(setup.packet_session, side, conditioner);
        let runtime = Self {
            client: core.is_client(),
            core: Arc::new(SharedCore::new(core)),
            io: io.handle(),
        };
        let pass = IoPass {
            io,
            datagrams: Vec::new(),
            outbound: Vec::new(),
            rest: HoldRest::default(),
        };
        (runtime, pass)
    }

    /// The IO's handle, through which a caller reaches what its kind offers, as an emulated
    /// network's server takes each client's wire.
    pub const fn handle(&self) -> &Io::Handle {
        &self.io
    }

    /// Whether the endpoint opens one packet session to its server, or takes its peers'.
    pub const fn is_client(&self) -> bool {
        self.client
    }

    /// Whether the endpoint ended: its IO failed, or it closed every packet session as it dropped.
    pub fn is_ended(&self) -> bool {
        self.lock().is_ended()
    }

    pub(crate) fn lock(&self) -> MutexGuard<'_, EndpointCore<C>> {
        self.core.lock()
    }

    /// A reader of the endpoint's vitals, which its host keeps apart from it.
    pub fn vitals_reader(&self) -> EndpointVitalsReader<C> {
        EndpointVitalsReader::new(Arc::clone(&self.core))
    }

    /// Starts the endpoint at `now`: a client connects, `carrier` its own, and a server accepts.
    pub fn start(&self, now: Instant, carrier: C) {
        self.lock().start(now, carrier);
        self.io.wake();
    }

    /// Stops the endpoint at `now` as its host's own carrier unlinks: nothing links after it, and
    /// each packet session the host has not heard of closes with `code`.
    pub fn stop(&self, now: Instant, code: AppCode) {
        self.lock().stop(now, code);
        self.io.wake();
    }

    /// One pass at `now`: a batch of the IO's datagrams, read outside the lock, the core over
    /// them and its timers, then what goes out, what the frame's steps sealed among it; again
    /// while a read fills its batch or the core left work for its next hold, the next read
    /// leaving room for the datagrams it kept.
    pub fn pass(&self, now: Instant, pass: &mut IoPass<Io>) {
        self.pass_holding(now, pass, &mut ());
    }

    /// A pass whose each hold of the lock `timing` runs.
    pub(crate) fn pass_holding(
        &self,
        now: Instant,
        pass: &mut IoPass<Io>,
        timing: &mut impl HoldTiming,
    ) {
        let started = OsInstant::now();
        while self.hold(now, pass, timing).again {}
        self.lock().vitals.passed(started.elapsed());
    }

    /// One hold of a pass at `now`, with the read before it and the send after it.
    fn hold(&self, now: Instant, pass: &mut IoPass<Io>, timing: &mut impl HoldTiming) -> Held {
        let IoPass {
            io,
            datagrams,
            outbound,
            rest,
        } = pass;
        let room = HOLD_BATCH.saturating_sub(rest.datagrams);
        let received = io.receive(datagrams, room);
        let full = datagrams.len() >= room;
        if received.is_err() {
            datagrams.clear();
            *rest = HoldRest::default();
            timing.hold(|| self.lock().fail());
            // The carriers learn that the IO failed.
            return Held {
                host_due: true,
                again: false,
            };
        }
        let mtu = |peer| io.mtu(peer);
        *rest = timing.hold(|| {
            let mut core = self.lock();
            core.intake(now, datagrams);
            core.pass(now, &mtu, outbound)
        });
        if !outbound.is_empty() {
            io.send(outbound);
        }
        Held {
            host_due: rest.host_due,
            again: full || !rest.is_empty(),
        }
    }

    /// The IO thread, which owns `pass`, until the endpoint closed all its packet sessions or its
    /// IO failed: it waits for a datagram, its next deadline or a wake, and runs a pass on the OS
    /// clock since `origin`. It raises `host_wake` after each hold that left the host work, and
    /// not at the pass's end, which a flood of datagrams may hold off, so a host that waits for
    /// it runs its frame then (11-net-stack/packet-session.md, The IO thread wakes the frame).
    pub fn run(&self, origin: OsInstant, mut pass: IoPass<Io>, host_wake: &Signal) {
        let now = || Instant::from_elapsed(origin.elapsed());
        let mut after_wait = false;
        loop {
            let started = OsInstant::now();
            loop {
                let held = self.hold(now(), &mut pass, &mut ());
                if held.host_due {
                    host_wake.raise();
                }
                if !held.again {
                    break;
                }
            }
            let timeout = {
                let mut core = self.lock();
                core.vitals.passed(started.elapsed());
                if after_wait {
                    core.vitals.woke();
                }
                after_wait = true;
                if core.is_ended() {
                    // What the end sealed since the last hold goes before the IO does.
                    core.take_outbound(&mut pass.outbound);
                    break;
                }
                core.arm()
                    .map(|deadline| deadline.saturating_duration_since(now()))
            };
            pass.io.wait(timeout);
        }
        pass.io.send(&mut pass.outbound);
    }

    /// The frame's first step at `now`, under one hold: each carried packet session hands the
    /// host's queues what it has, and the host hears the news.
    pub fn frame_start(&self, now: Instant, host: &mut impl Host<C>) {
        self.frame_start_holding(now, host, &mut ());
    }

    pub(crate) fn frame_start_holding(
        &self,
        now: Instant,
        host: &mut impl Host<C>,
        timing: &mut impl HoldTiming,
    ) {
        timing.hold(|| self.lock().frame_start(now, host));
    }

    /// The frame's last step at `now`, under one hold: each carried packet session takes what the
    /// host's queues give and seals what goes out, which the pass sends; then the pass's wake,
    /// when it has datagrams to send or a deadline it does not sleep to.
    pub fn frame_end(&self, now: Instant, host: &mut impl Host<C>) {
        self.frame_end_holding(now, host, &mut ());
    }

    pub(crate) fn frame_end_holding(
        &self,
        now: Instant,
        host: &mut impl Host<C>,
        timing: &mut impl HoldTiming,
    ) {
        let wake = timing.hold(|| {
            let mut core = self.lock();
            core.frame_end(now, host);
            core.is_wake_due()
        });
        if wake {
            self.io.wake();
        }
    }

    /// Closes every packet session with `AppCode::DROPPED` as the endpoint's host drops, and ends
    /// the pass: a thread's sends the closes as it ends, and a host that holds the pass sends
    /// them by [`flush`](Self::flush).
    pub fn close_all(&self) {
        self.lock().close_all();
        self.io.wake();
    }

    /// Sends what the frame's steps sealed since `pass`'s last hold, with no read and no hold of
    /// the core's work: the last send of a host that holds the pass and drops.
    pub fn flush(&self, pass: &mut IoPass<Io>) {
        self.lock().take_outbound(&mut pass.outbound);
        pass.io.send(&mut pass.outbound);
    }
}

/// What one hold of a pass came to.
#[derive(Debug, Clone, Copy)]
struct Held {
    /// It left the host work.
    host_due: bool,
    /// The pass goes on: the read filled its batch, or the core left work for the next hold.
    again: bool,
}

/// What runs each hold of an endpoint's lock: a host's own, `()`, runs it as it comes, and a
/// bench's times it.
pub(crate) trait HoldTiming {
    fn hold<R>(&mut self, held: impl FnOnce() -> R) -> R;
}

impl HoldTiming for () {
    fn hold<R>(&mut self, held: impl FnOnce() -> R) -> R {
        held()
    }
}

impl<Io: DatagramIo, C: Carrier> ClosePacketSession for EndpointRuntime<Io, C> {
    fn close(&self, now: Instant, key: PeerKey, code: AppCode) {
        self.lock().close(now, key, code);
        self.io.wake();
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::carrier::Carrier;
    use crate::datagram_io::DatagramIo;
    use crate::endpoint_core;
    use crate::endpoint_runtime::EndpointRuntime;
    use crate::packet_session_vitals::PacketSessionSection;

    /// The most items of work a hold of the endpoint's lock takes, as a bench fills the batch.
    pub const HOLD_BATCH: usize = endpoint_core::HOLD_BATCH;

    impl<Io: DatagramIo, C: Carrier> EndpointRuntime<Io, C> {
        /// The vitals since it opened of the packet session that `carrier` carries.
        pub fn packet_session_lifetime(&self, carrier: C) -> Option<PacketSessionSection> {
            self.lock().packet_session_lifetime(carrier)
        }
    }
}

#[cfg(test)]
mod tests;
