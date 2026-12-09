use campfire_console::{ConsoleAsk, ConsoleEvent, Reply, RequestId};
use tokio::sync::oneshot;

use crate::error::GameFailure;
use crate::event_ring::EventFilter;
use crate::game_end::GameEnd;

/// What a caller asks of a game's task, each answered through the sender it holds.
#[derive(Debug)]
pub(crate) enum GameCommand {
    /// Sends the game a request, and gives its id and where its reply comes.
    Ask {
        ask: ConsoleAsk,
        asked: oneshot::Sender<Result<Asked, GameFailure>>,
    },
    /// Gives up the reply of the request of this id, and asks the game to end its run.
    Cancel(RequestId),
    /// Reads the latest events of the game's log.
    Events {
        filter: EventFilter,
        events: oneshot::Sender<Vec<ConsoleEvent>>,
    },
    /// Stops the game, and gives its end.
    Stop { end: oneshot::Sender<GameEnd> },
}

/// A request a game's task sent: its id, and its reply, or the failure of a game that ended
/// before it.
#[derive(Debug)]
pub(crate) struct Asked {
    pub(crate) id: RequestId,
    pub(crate) reply: oneshot::Receiver<Result<Reply, GameFailure>>,
}
