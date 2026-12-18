use std::collections::BTreeMap;
use std::ffi::OsString;
use std::mem;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError, SyncSender};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

use campfire_console::{ConsoleOpening, Output};
use campfire_store::InputFile;
use tracing::info;

use crate::build_event::BuildEvent;
use crate::call_cancel::{CallCancel, CancelHold};
use crate::error::GameFailure;
use crate::game_client::{GameClient, StartedGame};
use crate::game_handle::GameHandle;
use crate::game_kind::{BuildProfile, GameKind};
use crate::game_limits::GameLimits;
use crate::line_reader::{LineReader, PipeLine};
use crate::line_tail::LineTail;
use crate::process_exit::ProcessExit;

/// The games this server started, each by its handle, and where their builds are: the
/// workspace's source directory, which its builds run in, and its target directory
/// (02-engine-core.md, The MCP server never builds itself).
#[derive(Debug)]
pub(crate) struct Games {
    source: PathBuf,
    target: PathBuf,
    /// This server's own binary, and its time of change as it started, which a newer build moves.
    own: Option<OwnBinary>,
    limits: GameLimits,
    table: Mutex<GameTable>,
}

/// The games that run, `limits.games` at most, and the handle of the next; closed as the server
/// stops, after which it takes no game.
#[derive(Debug)]
struct GameTable {
    next: GameHandle,
    games: BTreeMap<GameHandle, GameClient>,
    closed: bool,
}

/// This server's binary, and its time of change as the server started.
#[derive(Debug)]
struct OwnBinary {
    path: PathBuf,
    modified: SystemTime,
}

/// A game a call started: its handle, its opening line, and whether this server's own binary is
/// newer than its process.
#[derive(Debug)]
pub(crate) struct Launched {
    pub(crate) handle: GameHandle,
    pub(crate) opening: ConsoleOpening,
    pub(crate) own_newer: bool,
}

impl Games {
    /// The last lines of a failed build a failure names.
    const BUILD_TAIL: usize = 20;

    /// How long a build of both games may take, from nothing built.
    const BUILD_WAIT: Duration = Duration::from_mins(30);

    /// The build's events its wait has not taken, past which its pipes' threads wait.
    const BUILD_EVENTS: usize = 64;

    /// Games of the workspace whose target directory is `target`, in its parent, of this
    /// server's binary at `own`, when it knows it, each under `limits`.
    pub(crate) fn new(target: PathBuf, own: Option<PathBuf>, limits: GameLimits) -> Self {
        let source = target
            .parent()
            .expect("a target directory lies in the workspace")
            .to_owned();
        let own = own.and_then(|path| {
            let modified = InputFile::stamp(&path).ok()?.modified;
            Some(OwnBinary { path, modified })
        });
        Self {
            source,
            target,
            own,
            limits,
            table: Mutex::new(GameTable {
                next: GameHandle::FIRST,
                games: BTreeMap::new(),
                closed: false,
            }),
        }
    }

    /// Builds the games in `profile` through cargo, its output into the log, then starts
    /// `kind` with `args` and its console; refuses a game of another console's fingerprint, and
    /// one more game than `limits.games`, before it builds; `cancel` ends the build or the wait
    /// for the game's opening.
    pub(crate) fn start(
        &self,
        kind: GameKind,
        args: &[OsString],
        profile: BuildProfile,
        cancel: &CallCancel,
    ) -> Result<Launched, GameFailure> {
        self.table().room(self.limits.games)?;
        self.build(profile, cancel)?;
        self.launch(&kind.binary(&self.target, profile), args, cancel)
    }

    /// Starts the game `binary` with `args` and its console, as `start` does once it built.
    pub(crate) fn launch(
        &self,
        binary: &Path,
        args: &[OsString],
        cancel: &CallCancel,
    ) -> Result<Launched, GameFailure> {
        self.table().room(self.limits.games)?;
        let StartedGame { game, opening } =
            GameClient::start(binary, args, &self.source, self.limits, cancel)?;
        let own = Output::fingerprint();
        if opening.fingerprint != own {
            game.stop();
            return Err(GameFailure::Fingerprint {
                game: opening.fingerprint,
                server: own,
            });
        }
        // Another call may have started a game while this one did.
        let placed = self.table().place(game.clone(), self.limits.games);
        let handle = match placed {
            Ok(handle) => handle,
            Err(full) => {
                game.stop();
                return Err(full);
            }
        };
        let own_newer = self.own.as_ref().is_some_and(|own| {
            let now = InputFile::stamp(&own.path).map(|stamp| stamp.modified);
            now.is_ok_and(|now| now > own.modified)
        });
        Ok(Launched {
            handle,
            opening,
            own_newer,
        })
    }

    /// The game of `handle`, or the only one with none.
    pub(crate) fn get(&self, handle: Option<GameHandle>) -> Result<GameClient, GameFailure> {
        let table = self.table();
        let handle = chosen(&table.games, handle)?;
        Ok(table.games[&handle].clone())
    }

    /// Stops the game of `handle`, or the only one, and gives its handle and exit status; the game
    /// leaves the table under the lock that found it, so a second stop of it finds none.
    pub(crate) fn stop(&self, handle: Option<GameHandle>) -> Result<GameStopped, GameFailure> {
        let (handle, game) = {
            let mut table = self.table();
            let handle = chosen(&table.games, handle)?;
            let game = table.games.remove(&handle).expect("the game it chose");
            (handle, game)
        };
        let status = game.stop().status;
        Ok(GameStopped { handle, status })
    }

    /// Stops every game at once and takes no more, as this server stops (02-engine-core.md, A
    /// game stops as its console's input ends), so the stop of all takes the patience of one.
    pub(crate) fn stop_all(&self) {
        let games = {
            let mut table = self.table();
            table.closed = true;
            mem::take(&mut table.games)
        };
        let stopping: Vec<_> = games.values().map(GameClient::stopping).collect();
        for ended in stopping {
            ended.recv().expect("a game's thread answers each command");
        }
    }

    fn table(&self) -> MutexGuard<'_, GameTable> {
        (self.table.lock()).expect("no code panics holding the table of games")
    }

    /// Builds both games in `profile` through its cargo alias, each line of its output into the
    /// log as it comes; a build that fails fails with its last lines, and one past
    /// [`Self::BUILD_WAIT`], or whose call `cancel` fires, is ended.
    fn build(&self, profile: BuildProfile, cancel: &CallCancel) -> Result<(), GameFailure> {
        let mut cargo = Command::new("cargo")
            .arg(profile.command())
            .current_dir(&self.source)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(GameFailure::Cargo)?;
        let (events, built) = mpsc::sync_channel(Self::BUILD_EVENTS);
        let pipes = [
            LineReader::new(
                cargo.stdout.take().expect("a piped output"),
                self.limits.line_len,
            )
            .read_on_thread({
                let events = events.clone();
                move |line| Self::hear_build(&events, line)
            }),
            LineReader::new(
                cargo.stderr.take().expect("a piped standard error"),
                self.limits.line_len,
            )
            .read_on_thread({
                let events = events.clone();
                move |line| Self::hear_build(&events, line)
            }),
        ];
        cancel.hold(CancelHold::Build(events));
        let deadline = Instant::now() + Self::BUILD_WAIT;
        let mut tail = LineTail::new(Self::BUILD_TAIL);
        let mut open = pipes.len();
        let read = loop {
            if open == 0 {
                break Ok(());
            }
            let wait = deadline.saturating_duration_since(Instant::now());
            match built.recv_timeout(wait) {
                Ok(BuildEvent::Line(line)) => {
                    info!(%line, "the build of the games");
                    tail.push(&line);
                }
                Ok(BuildEvent::PipeEnded) => open -= 1,
                Ok(BuildEvent::PipeFailed(error)) => break Err(GameFailure::BuildOutput(error)),
                Ok(BuildEvent::Cancelled) => break Err(GameFailure::Cancelled),
                Err(RecvTimeoutError::Timeout) => {
                    break Err(GameFailure::BuildTime {
                        waited: Self::BUILD_WAIT,
                    });
                }
                Err(RecvTimeoutError::Disconnected) => {
                    unreachable!("the cancel's hold keeps a sender")
                }
            }
        };
        cancel.release();
        if let Err(failure) = read {
            cargo.kill().ok();
            cargo.wait().ok();
            return Err(failure);
        }
        let status = cargo.wait().map_err(GameFailure::Cargo)?;
        if status.success() {
            return Ok(());
        }
        Err(GameFailure::Build {
            status: status.into(),
            tail: tail.text(),
        })
    }

    /// A line of the build's output, to its wait; whether the pipe's thread reads on.
    fn hear_build(events: &SyncSender<BuildEvent>, line: PipeLine<'_>) -> bool {
        let event = match line {
            PipeLine::Line(line) => BuildEvent::Line(String::from_utf8_lossy(line).into_owned()),
            PipeLine::Ended => BuildEvent::PipeEnded,
            PipeLine::Failed(error) => BuildEvent::PipeFailed(error),
        };
        events.send(event).is_ok()
    }
}

impl GameTable {
    /// Fails when `most` games run, or the table closed.
    fn room(&self, most: usize) -> Result<(), GameFailure> {
        if self.closed {
            return Err(GameFailure::Closed);
        }
        if self.games.len() < most {
            return Ok(());
        }
        Err(GameFailure::TooManyGames {
            games: self.games.keys().copied().collect(),
        })
    }

    /// Takes `game` under a new handle, with room among `most`.
    fn place(&mut self, game: GameClient, most: usize) -> Result<GameHandle, GameFailure> {
        self.room(most)?;
        let handle = self.next;
        self.next = handle.next();
        self.games.insert(handle, game);
        Ok(handle)
    }
}

/// The handle of `games`' game of `handle`, or of the only one with none.
fn chosen<G>(
    games: &BTreeMap<GameHandle, G>,
    handle: Option<GameHandle>,
) -> Result<GameHandle, GameFailure> {
    let handles = || games.keys().copied().collect::<Vec<GameHandle>>();
    match handle {
        Some(handle) if games.contains_key(&handle) => Ok(handle),
        Some(handle) => Err(GameFailure::UnknownHandle {
            handle,
            games: handles(),
        }),
        None => match games.len() {
            0 => Err(GameFailure::NoGame),
            1 => Ok(*games.keys().next().expect("one game")),
            _ => Err(GameFailure::Several { games: handles() }),
        },
    }
}

/// A game a stop ended: its handle and its exit status.
#[derive(Debug)]
pub(crate) struct GameStopped {
    pub(crate) handle: GameHandle,
    pub(crate) status: ProcessExit,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_is_chosen_by_its_handle_or_as_the_only_one() {
        let [first, second] = [GameHandle::FIRST, GameHandle::FIRST.next()];
        let none = BTreeMap::<GameHandle, u8>::new();
        let one = BTreeMap::from([(first, 0_u8)]);
        let two = BTreeMap::from([(first, 0_u8), (second, 0)]);
        assert!(matches!(chosen(&none, None), Err(GameFailure::NoGame)));
        assert_eq!(chosen(&one, None).unwrap(), first);
        assert_eq!(chosen(&two, Some(second)).unwrap(), second);
        assert_eq!(
            chosen(&two, None).unwrap_err().to_string(),
            "several games run, [1, 2]; name one by its handle"
        );
        // A game a stop removed is unknown to the next.
        assert_eq!(
            chosen(&one, Some(second)).unwrap_err().to_string(),
            "no game has the handle 2; the games are [1]"
        );
    }
}
