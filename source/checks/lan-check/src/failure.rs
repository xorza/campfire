use campfire_codec::JsonValue;
use campfire_common::{PlayerSlot, StateHash, Tick};
use campfire_log::LogLevel;
use campfire_protocol::ListingPhase;
use campfire_session::LinkLossCause;
use derive_more::Display;

use crate::process::Process;
use crate::process_outcome::ProcessOutcome;
use crate::session_kind::SessionKind;

/// One way a LAN match failed the check.
#[derive(Debug, Display, Clone, PartialEq, Eq)]
pub(crate) enum CheckFailure {
    /// A process did not end with success; never with `ProcessOutcome::Succeeded`.
    #[display("{process} {outcome}")]
    Ended {
        process: Process,
        outcome: ProcessOutcome,
    },
    /// The process the check stops mid-match ended before it, as `outcome` says.
    #[display("{process} {outcome}, before the check stopped it")]
    NotStopped {
        process: Process,
        outcome: ProcessOutcome,
    },
    /// A process logged a warning or an error: a refused join or input among them.
    #[display("{process} logged {level:?} from {target}: {fields}")]
    Warned {
        process: Process,
        level: LogLevel,
        target: String,
        fields: JsonValue,
    },
    /// The server never said it listens.
    #[display("the server never listened")]
    NeverListened,
    /// The relay gave no listing of the server's session.
    #[display("the relay gave no listing of the session")]
    NeverListed,
    /// The session's listing names another join than the server listens by.
    #[display("the session's listing names another join than the server listens by")]
    ListedElsewhere,
    /// The relay's last listing of the session does not say it ended.
    #[display("the relay's last listing of the session is {last:?}, where its end lists it ended")]
    NotUnlisted { last: Option<ListingPhase> },
    /// A bot never learned its player slot: it did not join, or its match did not start.
    #[display("bot {bot} never learned its player slot")]
    NoPlayerSlot { bot: usize },
    /// A bot sent another number of orders than its script holds.
    #[display("bot {bot} sent {sent} orders of its script's {scripted}")]
    OrderCount {
        bot: usize,
        sent: usize,
        scripted: usize,
    },
    /// The server logged another number of inputs of a player slot and stamp than its bot sent.
    #[display("player slot {} sent {sent} inputs stamped {}, and the server logged {logged}", player_slot.get(), stamp.get())]
    Unlogged {
        player_slot: PlayerSlot,
        stamp: Tick,
        sent: usize,
        logged: usize,
    },
    /// The server applied an input in another tick than its stamp, or than the next tick as it
    /// read one that came after its stamp.
    #[display("the input of player slot {} stamped {} took effect in tick {}, read as tick {} came next", player_slot.get(), stamp.get(), tick.get(), next_tick.get())]
    Moved {
        player_slot: PlayerSlot,
        stamp: Tick,
        tick: Tick,
        next_tick: Tick,
    },
    /// The impostor bot did not exit with failure: it linked, or it still ran at the deadline.
    #[display("the impostor bot {outcome}, where it must exit with failure")]
    ImpostorNotRefused { outcome: ProcessOutcome },
    /// The impostor bot did not log why its link failed.
    #[display("the impostor bot did not log its lost link")]
    ImpostorSilent,
    /// The impostor bot's link ended by another cause than the server's key, which no pin takes.
    #[display("the impostor bot's link ended by {cause:?}, where the server's key must refuse it")]
    ImpostorNotWrongKey { cause: LinkLossCause },
    /// The host of the session did not say it wrote the session log.
    #[display("{session} did not write the session log")]
    NoLog { session: SessionKind },
    /// The verifier did not give a final hash.
    #[display("the verifier of {session}'s log gave no final hash")]
    NotVerified { session: SessionKind },
    /// The verifier's final hash is not the host's.
    #[display("the verifier's final hash {verifier} is not {session}'s {host}")]
    OtherHash {
        session: SessionKind,
        host: StateHash,
        verifier: StateHash,
    },
    /// A process logged a bound whose peak passed three quarters of it.
    #[display("{process} neared a bound's end: {fields}")]
    NearBound { process: Process, fields: JsonValue },
    /// The host of a session logged no sample of its vitals, not even its exit's.
    #[display("{session} logged no sample of its vitals")]
    NoVitals { session: SessionKind },
    /// The host of a session logged a number of late inputs its vitals did not count.
    #[display("{session} logged {logged} late inputs, and its vitals counted {counted}")]
    LateInputs {
        session: SessionKind,
        logged: u64,
        counted: u64,
    },
}
