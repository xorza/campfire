use std::sync::mpsc::{Receiver, SyncSender};

use campfire_console::{ConsoleAsk, ConsoleEvent, Reply, RequestId};

use crate::error::GameFailure;
use crate::event_ring::EventFilter;
use crate::game_end::GameEnd;

/// What a caller asks of a game's thread, each answered through the sender it holds.
#[derive(Debug)]
pub(crate) enum GameCommand {
    /// Sends the game a request, and gives its id and where its reply comes.
    Ask {
        ask: ConsoleAsk,
        asked: SyncSender<Result<Asked, GameFailure>>,
    },
    /// Gives up the request of this id, whose caller hears the cancel, and asks the game to end
    /// its run.
    Cancel(RequestId),
    /// Reads the latest events of the game's log.
    Events {
        filter: EventFilter,
        events: SyncSender<Vec<ConsoleEvent>>,
    },
    /// Stops the game, and gives its end to one who waits for it.
    Stop { end: Option<SyncSender<GameEnd>> },
}

/// A request a game's thread sent: its id, and its reply, or the failure of a game that ended
/// before it.
#[derive(Debug)]
pub(crate) struct Asked {
    pub(crate) id: RequestId,
    pub(crate) reply: Receiver<Result<Reply, GameFailure>>,
}
