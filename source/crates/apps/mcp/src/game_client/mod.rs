use std::ffi::OsString;
use std::future;
use std::path::Path;
use std::process::Stdio;

use campfire_console::{ConsoleAnswer, ConsoleAsk, ConsoleEvent, ConsoleOpening, Reply};
use tokio::process::Command;
use tokio::sync::{mpsc, oneshot};
use tokio::time;

use crate::error::GameFailure;
use crate::event_ring::EventFilter;
use crate::game_command::{Asked, GameCommand};
use crate::game_end::GameEnd;
use crate::game_limits::GameLimits;
use crate::game_process::GameProcess;

/// A game this server started, with its console on the game's standard streams, as its callers
/// hold it: the sender of its task's commands (02-engine-core.md, A game is one task). The game
/// is stopped once its last client is gone.
#[derive(Debug, Clone)]
pub(crate) struct GameClient {
    commands: mpsc::Sender<GameCommand>,
}

/// A game that started, and its opening line.
#[derive(Debug)]
pub(crate) struct StartedGame {
    pub(crate) game: GameClient,
    pub(crate) opening: ConsoleOpening,
}

impl GameClient {
    /// The commands a game's task has not taken, past which a caller's send waits.
    const COMMANDS: usize = 16;

    /// Starts `binary` with `args` and its console on its standard streams, in the directory
    /// `dir`, whence its command line's paths are read, and gives it once its opening line came. A game that exits before fails with its exit status, and one whose
    /// opening does not come within `limits.opening_wait` is stopped.
    pub(crate) async fn start(
        binary: &Path,
        args: &[OsString],
        dir: &Path,
        limits: GameLimits,
    ) -> Result<StartedGame, GameFailure> {
        let child = Command::new(binary)
            .args(args)
            .current_dir(dir)
            .arg("--console")
            .arg("stdio")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(GameFailure::Spawn)?;
        let (commands, taken) = mpsc::channel(Self::COMMANDS);
        let (opened, opening) = oneshot::channel();
        tokio::spawn(GameProcess::new(child, taken, opened, limits).run());
        let game = Self { commands };
        match time::timeout(limits.opening_wait, opening).await {
            Ok(Ok(opening)) => Ok(StartedGame { game, opening }),
            Ok(Err(_)) => Err(game.stop().await.into()),
            Err(_) => Err(GameFailure::NoOpening {
                waited: limits.opening_wait,
                errors: game.stop().await.errors,
            }),
        }
    }

    /// Sends `ask` and gives the game's reply; a refusal fails, and so does a game that exited.
    pub(crate) async fn ask(&self, ask: ConsoleAsk) -> Result<Reply, GameFailure> {
        self.ask_until(ask, future::pending()).await
    }

    /// Sends `ask` and gives the game's reply, as `ask` does, until `cancelled` comes: the game
    /// is then asked to end the run `ask` started, and the reply is given up, as MCP's cancel
    /// asks (08-sessions.md, A cancel pauses the run).
    pub(crate) async fn ask_until(
        &self,
        ask: ConsoleAsk,
        cancelled: impl Future<Output = ()>,
    ) -> Result<Reply, GameFailure> {
        let (asked, sent) = oneshot::channel();
        self.send(GameCommand::Ask { ask, asked }).await;
        let Asked { id, reply } = sent.await.expect("a game's task answers each command")?;
        let reply = tokio::select! {
            reply = reply => reply.expect("a game's task answers or fails each call it holds"),
            () = cancelled => {
                self.send(GameCommand::Cancel(id)).await;
                return Err(GameFailure::Cancelled);
            }
        }?;
        match reply.answer {
            ConsoleAnswer::Refused(refusal) => Err(GameFailure::Refused(refusal)),
            _ => Ok(reply),
        }
    }

    /// The latest events of the game's log `filter` takes, the oldest first.
    pub(crate) async fn events(&self, filter: EventFilter) -> Vec<ConsoleEvent> {
        let (events, read) = oneshot::channel();
        self.send(GameCommand::Events { filter, events }).await;
        read.await.expect("a game's task answers each command")
    }

    /// Stops the game and gives how it ended; a game that ended gives its end again.
    pub(crate) async fn stop(&self) -> GameEnd {
        let (end, ended) = oneshot::channel();
        self.send(GameCommand::Stop { end }).await;
        ended.await.expect("a game's task answers each command")
    }

    async fn send(&self, command: GameCommand) {
        self.commands
            .send(command)
            .await
            .expect("a game's task outlives its clients");
    }
}

#[cfg(test)]
mod tests;
