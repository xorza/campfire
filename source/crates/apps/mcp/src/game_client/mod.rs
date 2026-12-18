use std::ffi::OsString;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};

use campfire_console::{ConsoleAnswer, ConsoleAsk, ConsoleEvent, ConsoleOpening, Reply};
use campfire_threads::{Job, Worker};

use crate::call_cancel::{CallCancel, CancelHold};
use crate::error::GameFailure;
use crate::event_ring::EventFilter;
use crate::game_command::{Asked, GameCommand};
use crate::game_end::GameEnd;
use crate::game_event::GameEvent;
use crate::game_limits::GameLimits;
use crate::game_process::GameProcess;

/// A game this server started, with its console on the game's standard streams, as its callers
/// hold it: the sender of its thread's events (02-engine-core.md, A game is one thread). The game
/// is stopped once its last client is gone, whose drop then waits for its thread's end.
#[derive(Debug, Clone)]
pub(crate) struct GameClient {
    link: Arc<GameLink>,
}

/// The one link of a game's clients to its thread.
#[derive(Debug)]
struct GameLink {
    events: SyncSender<GameEvent>,
    /// Dropped after `Drop` released the game, so it joins a thread that ends.
    _thread: Worker,
}

/// A game that started, and its opening line.
#[derive(Debug)]
pub(crate) struct StartedGame {
    pub(crate) game: GameClient,
    pub(crate) opening: ConsoleOpening,
}

impl GameClient {
    /// The events a game's thread has not taken, past which a sender waits.
    const EVENTS: usize = 64;

    /// Starts `binary` with `args` and its console on its standard streams, in the directory
    /// `dir`, whence its command line's paths are read, and gives it once its opening line came.
    /// A game that exits before fails with its exit status, and one whose opening does not come
    /// within `limits.opening_wait`, or whose call `cancel` fires, is stopped.
    pub(crate) fn start(
        binary: &Path,
        args: &[OsString],
        dir: &Path,
        limits: GameLimits,
        cancel: &CallCancel,
    ) -> Result<StartedGame, GameFailure> {
        let child = Command::new(binary)
            .args(args)
            .current_dir(dir)
            .arg("--console")
            .arg("stdio")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(GameFailure::Spawn)?;
        let (events, taken) = mpsc::sync_channel(Self::EVENTS);
        let (opened, opening) = mpsc::sync_channel(1);
        let process = GameProcess::new(child, &events, taken, opened, limits);
        let thread = Worker::start(Job::McpGame, move || process.run());
        let game = Self {
            link: Arc::new(GameLink {
                events,
                _thread: thread,
            }),
        };
        cancel.hold(game.hold(GameCommand::Stop { end: None }));
        let opening = opening.recv_timeout(limits.opening_wait);
        cancel.release();
        match opening {
            Ok(opening) => Ok(StartedGame { game, opening }),
            Err(RecvTimeoutError::Disconnected) => Err(game.stop().into()),
            Err(RecvTimeoutError::Timeout) => Err(GameFailure::NoOpening {
                waited: limits.opening_wait,
                errors: game.stop().errors,
            }),
        }
    }

    /// Sends `ask` and gives the game's reply; a refusal fails, and so does a game that exited.
    pub(crate) fn ask(&self, ask: ConsoleAsk) -> Result<Reply, GameFailure> {
        self.ask_until(ask, &CallCancel::default())
    }

    /// Sends `ask` and gives the game's reply, as `ask` does, until `cancel` fires: the game is
    /// then asked to end the run `ask` started, and the reply is given up, as MCP's cancel asks
    /// (08-sessions.md, A cancel pauses the run).
    pub(crate) fn ask_until(
        &self,
        ask: ConsoleAsk,
        cancel: &CallCancel,
    ) -> Result<Reply, GameFailure> {
        let Asked { id, reply } = self.asked(ask)?;
        cancel.hold(self.hold(GameCommand::Cancel(id)));
        let reply = reply.recv();
        cancel.release();
        let reply = reply.expect("a game's thread answers or fails each call it holds")?;
        match reply.answer {
            ConsoleAnswer::Refused(refusal) => Err(GameFailure::Refused(refusal)),
            _ => Ok(reply),
        }
    }

    /// Sends `ask`, and gives its id and where its reply comes.
    fn asked(&self, ask: ConsoleAsk) -> Result<Asked, GameFailure> {
        let (asked, sent) = mpsc::sync_channel(1);
        self.send(GameCommand::Ask { ask, asked });
        sent.recv().expect("a game's thread answers each command")
    }

    /// The latest events of the game's log `filter` takes, the oldest first.
    pub(crate) fn events(&self, filter: EventFilter) -> Vec<ConsoleEvent> {
        let (events, read) = mpsc::sync_channel(1);
        self.send(GameCommand::Events { filter, events });
        read.recv().expect("a game's thread answers each command")
    }

    /// Stops the game and gives how it ended; a game that ended gives its end again.
    pub(crate) fn stop(&self) -> GameEnd {
        self.stopping()
            .recv()
            .expect("a game's thread answers each command")
    }

    /// Starts the game's stop, and gives where its end comes, so several games stop at once.
    pub(crate) fn stopping(&self) -> Receiver<GameEnd> {
        let (end, ended) = mpsc::sync_channel(1);
        self.send(GameCommand::Stop { end: Some(end) });
        ended
    }

    /// The wait on the game whose cancel sends its thread `command`.
    fn hold(&self, command: GameCommand) -> CancelHold {
        CancelHold::Game {
            events: self.link.events.clone(),
            event: GameEvent::Command(command),
        }
    }

    fn send(&self, command: GameCommand) {
        self.link
            .events
            .send(GameEvent::Command(command))
            .expect("a game's thread outlives its clients");
    }
}

impl Drop for GameLink {
    fn drop(&mut self) {
        self.events.send(GameEvent::Released).ok();
    }
}

#[cfg(test)]
mod tests;
