use std::io;
use std::time::Duration;

use campfire_codec::JsonError;
use campfire_console::{ConsoleRefusal, Fingerprint};
use thiserror::Error;

use crate::game_handle::GameHandle;
use crate::line_reader::LineError;
use crate::process_exit::ProcessExit;

/// Why a tool's call of a game fails, each case with what the caller should change; its text is
/// the call's result, which the agent reads.
#[derive(Debug, Error)]
pub(crate) enum GameFailure {
    #[error("no game runs; start one with game_start")]
    NoGame,
    #[error("no game has the handle {handle}; the games are {games:?}")]
    UnknownHandle {
        handle: GameHandle,
        games: Vec<GameHandle>,
    },
    #[error("several games run, {games:?}; name one by its handle")]
    Several { games: Vec<GameHandle> },
    #[error("as many games run as this server holds, {games:?}; stop one with game_stop")]
    TooManyGames { games: Vec<GameHandle> },
    #[error("the build failed with {status}; its last lines:\n{tail}")]
    Build { status: ProcessExit, tail: String },
    #[error("the build ran past {waited:?} and was ended; build the games in a terminal")]
    BuildTime { waited: Duration },
    #[error("the build's output does not read")]
    BuildOutput(#[source] LineError),
    #[error("the game's binary does not start")]
    Spawn(#[source] io::Error),
    #[error("cargo does not start to build the games")]
    Cargo(#[source] io::Error),
    #[error(
        "the game's console is of other types, fingerprint {game}, and this server's {server}: \
         build both again, and restart this server (/mcp) when its own build is the older"
    )]
    Fingerprint {
        game: Fingerprint,
        server: Fingerprint,
    },
    #[error("the game exited, {status}; its last errors:\n{errors}")]
    Exited { status: ProcessExit, errors: String },
    #[error("the game opened no console in {waited:?} and was stopped; its last errors:\n{errors}")]
    NoOpening { waited: Duration, errors: String },
    #[error(
        "the game has {waiting} calls it has not answered and takes no more; wait for one, or \
         stop the game with game_stop"
    )]
    Busy { waiting: usize },
    #[error("the game's input is closed, as it stops; start a game with game_start")]
    NoInput,
    #[error("the game refused the request: {0:?}")]
    Refused(ConsoleRefusal),
    #[error("the call's arguments do not read")]
    Arguments(#[source] JsonError),
    #[error("the call was cancelled")]
    Cancelled,
    #[error("this server stops, and starts no game")]
    Closed,
    #[error("{calls} calls run, as many as this server holds; wait for one to end")]
    TooManyCalls { calls: usize },
}
