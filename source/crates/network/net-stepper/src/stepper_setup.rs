use core::num::NonZeroU32;
use core::time::Duration;

use campfire_common::Secret;
use campfire_math::TickRate;
use campfire_net_emulator::{DuplexModel, StreamSeed};
use campfire_net_packets::PacketSessionSetup;
use campfire_net_udp::{ServerIdentity, ServerSecret};

use crate::client_kind::ClientKind;

/// The tick rate of a stepper by default, 100 Hz, whose 10 ms period is also its frame interval.
const TICK_RATE: TickRate = TickRate::hertz(NonZeroU32::new(100).unwrap());

/// The frames a stepper's clients are ready within by default, half a second of them.
const READY_FRAMES: usize = 50;

/// The ALPN of every sealed link of a stepper by default.
const ALPN: &[u8] = b"campfire-stepper";

/// The secret of the server's raw key by default, which each sealed client pins.
const SECRET: [u8; 32] = [7; 32];

/// What `Stepper::new` does once its apps exist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Init {
    /// Starts the server, connects every client and steps once, then until each is ready.
    Ready,
    /// Leaves the apps unstarted, for the test to configure and call `Stepper::init`.
    Deferred,
}

/// The settings a `Stepper` starts from.
#[derive(Debug)]
pub struct StepperSetup {
    /// The interval of `Stepper::frame_step`, and of every client's frames in `Stepper::run_for`
    /// until `Stepper::set_frame_interval` changes one.
    pub frame_interval: Duration,
    /// The interval of the server's frames in `Stepper::run_for`, until
    /// `Stepper::set_frame_interval` changes it.
    pub server_frame_interval: Duration,
    pub tick_rate: TickRate,
    /// The kind of every remote client, which the server's one endpoint takes, whatever their
    /// count (11-net-stack/testing.md, The stepper's remote clients are all plain or all sealed).
    pub kind: ClientKind,
    /// How many remote clients it starts with.
    pub clients: usize,
    pub init: Init,
    /// The most frames `Stepper::init` steps for every client to be connected and ready.
    pub ready_frames: usize,
    /// How each remote client's link carries packets.
    pub link: DuplexModel,
    /// The packet sessions of every endpoint: their keep-alive, idle timeout and rate.
    pub packet_session: PacketSessionSetup,
    /// The root of the run's streams, which a run that draws more of its own splits before it
    /// gives the rest here.
    pub seed: StreamSeed,
    /// Makes the identity of the server's sealed endpoint, at each start of the server, which
    /// each sealed client pins: a fixed raw key by default.
    pub identity: fn() -> ServerIdentity,
    /// The ALPN of every sealed link.
    pub alpn: &'static [u8],
}

impl StepperSetup {
    /// `clients` remote clients of `kind`.
    pub fn with_clients(kind: ClientKind, clients: usize) -> Self {
        Self {
            frame_interval: TICK_RATE.period(),
            server_frame_interval: TICK_RATE.period(),
            tick_rate: TICK_RATE,
            kind,
            clients,
            init: Init::Ready,
            ready_frames: READY_FRAMES,
            link: DuplexModel::default(),
            packet_session: PacketSessionSetup::default(),
            seed: StreamSeed::new(0),
            identity: Self::raw_key,
            alpn: ALPN,
        }
    }

    /// The server's identity by default: a raw key, the same at each run.
    fn raw_key() -> ServerIdentity {
        ServerIdentity::raw_key(ServerSecret::new(Secret::new(SECRET)))
    }

    /// One remote client.
    pub fn single() -> Self {
        Self::with_clients(ClientKind::Plain, 1)
    }

    /// `n` remote clients.
    pub fn with_plain_clients(n: usize) -> Self {
        Self::with_clients(ClientKind::Plain, n)
    }
}
