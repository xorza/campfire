use std::path::PathBuf;

use campfire_bots::OrderScriptError;
use campfire_codec::TomlError;
use campfire_common::Version;
use campfire_protocol::{ConnectError, DelegationError, LogError, SessionId};
use campfire_runner::ServerInputRefusal;
use campfire_store::{DurableDirCreateError, DurableDirError, DurableError, PathError, ReadError};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Why the server refused a player's join.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error, Serialize, Deserialize)]
pub enum JoinError {
    #[error(transparent)]
    Delegation(DelegationError),
    #[error(transparent)]
    Connect(ConnectError),
    /// Every player slot was taken by the time the join arrived.
    #[error("every player slot is taken")]
    Full,
    /// After the start, no player slot is the player's, open to them or a bot's they may take.
    #[error("no player slot is the player's or open to them")]
    NoPlayerSlot,
    /// The log refused what the join would change.
    #[error(transparent)]
    Refused(ServerInputRefusal),
    /// Every spectator's place the session admits is taken.
    #[error("every spectator's place is taken")]
    NoSpectatorPlace,
}

/// Why a chain's history gives no head at a seq.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub(crate) enum HeadAt {
    /// The seq is before where the server's word put the chain, at the history's start or a
    /// receipt: a copy of the server's there lost inputs it held.
    #[error("the seq is before the server's word")]
    Confirmed,
    /// The seq is before the history's window, which let its head go.
    #[error("the seq is before the window")]
    Forgotten,
    /// The seq is past the chain's newest input.
    #[error("the seq is past the chain")]
    Ahead,
}

/// Why a client refused a receipt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error, Serialize, Deserialize)]
pub enum ReceiptRefusal {
    /// The client plays no match, nor left one whose link is still open.
    #[error("the client plays no match, nor left one whose link is still open")]
    NotPlaying,
    /// The server key did not sign it.
    #[error("the server key did not sign it")]
    BadSignature,
    /// It names another session, player slot or delegation than the player's.
    #[error("it names another session, player slot or delegation")]
    Other,
    /// It names a head that is not the player's at its seq, or a seq past the client's chain.
    #[error("it names a head that is not the player's at its seq")]
    OtherHead,
    /// It names a seq before the window of the client's history, which let its head go.
    #[error("it names a seq before the client's window")]
    Forgotten,
    /// It names an earlier seq than the one the client keeps.
    #[error("it names an earlier seq than the kept receipt")]
    Older,
}

/// Why a server refused a player's journal command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error, Serialize, Deserialize)]
pub enum JournalRefusal {
    /// Only a local server takes a player's saves and loads.
    #[error("only a local server takes a player's saves and loads")]
    NotLocal,
    /// The mode's `[saves] by` is `mode`: it alone saves.
    #[error("the mode alone saves")]
    ByMode,
    /// The server keeps no data to write a save into.
    #[error("the server keeps no data to save into")]
    NoData,
    /// The session holds no save to load.
    #[error("the session holds no save to load")]
    NoSave,
    /// The session's log has no room for the load's record.
    #[error("the session's log has no room for a load")]
    LogFull,
    /// The server replays a published log, which it keeps no save of.
    #[error("a replay keeps no save")]
    Replay,
}

/// Why an order script's file does not give a script.
#[derive(Debug, Error)]
pub enum OrderFileError {
    #[error("the order script does not read")]
    Read(#[source] PathError<ReadError>),
    #[error("{} holds no order script", .path.display())]
    Script {
        path: PathBuf,
        #[source]
        error: OrderScriptError,
    },
}

/// Why a report's facts do not read.
#[derive(Debug, Error)]
pub enum ReportReadError {
    #[error(transparent)]
    File(#[from] PathError<ReadError>),
    #[error(transparent)]
    Toml(#[from] TomlError),
    /// The report is of another release, whose packages and log this one need not read.
    #[error("the report is of release {0}")]
    OtherRelease(Version),
}

/// Why a report does not read whole: its facts, its log, or a log of another session than its
/// facts name, as a folder whose log was copied from another report holds.
#[derive(Debug, Error)]
pub enum ReportError {
    #[error("the report's facts do not read")]
    Facts(#[source] ReportReadError),
    #[error("the report's log does not read")]
    Log(#[source] ReportLogError),
    #[error("the report's facts name session {facts}, and its log is of session {log}")]
    OtherSession { facts: SessionId, log: SessionId },
}

/// Why a report's log does not read: a remote match's report holds none.
#[derive(Debug, Error)]
pub enum ReportLogError {
    #[error(transparent)]
    File(#[from] PathError<ReadError>),
    #[error("the report's log does not decode")]
    Decode(#[from] LogError),
}

/// Why a file of a player's report was not written, by its step, each of which its path's error
/// names.
#[derive(Debug, Error)]
pub enum ReportWriteError {
    /// The reports' folder or the report's was not made.
    #[error(transparent)]
    Dir(#[from] PathError<DurableDirError>),
    /// The report's own folder was not made new.
    #[error(transparent)]
    NewDir(#[from] PathError<DurableDirCreateError>),
    #[error(transparent)]
    File(#[from] PathError<DurableError>),
}

/// Why `CAMPFIRE_VITALS` sets no period of the vitals' log.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum VitalsPeriodRefused {
    #[error("the variable is not Unicode")]
    NotUnicode,
    #[error("{0:?} is no count of seconds from 1")]
    NotSeconds(String),
}
