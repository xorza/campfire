use std::collections::BTreeMap;
use std::ffi::OsString;
use std::mem;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime};

use campfire_console::{ConsoleOpening, Output};
use campfire_store::InputFile;
use tokio::process::Command;
use tokio::task::JoinSet;
use tokio::time;
use tracing::info;

use crate::error::GameFailure;
use crate::game_client::{GameClient, StartedGame};
use crate::game_handle::GameHandle;
use crate::game_kind::{BuildProfile, GameKind};
use crate::game_limits::GameLimits;
use crate::line_reader::LineReader;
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
    /// Held across no await, so the standard mutex serves, as tokio's documentation of its own
    /// advises.
    table: Mutex<GameTable>,
}

/// The games that run, `limits.games` at most, and the handle of the next.
#[derive(Debug)]
struct GameTable {
    next: GameHandle,
    games: BTreeMap<GameHandle, GameClient>,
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
            }),
        }
    }

    /// Builds the games in `profile` through cargo, its output into the log, then starts
    /// `kind` with `args` and its console; refuses a game of another console's fingerprint, and
    /// one more game than `limits.games`, before it builds.
    pub(crate) async fn start(
        &self,
        kind: GameKind,
        args: &[OsString],
        profile: BuildProfile,
    ) -> Result<Launched, GameFailure> {
        self.table().room(self.limits.games)?;
        self.build(profile).await?;
        self.launch(&kind.binary(&self.target, profile), args).await
    }

    /// Starts the game `binary` with `args` and its console, as `start` does once it built.
    pub(crate) async fn launch(
        &self,
        binary: &Path,
        args: &[OsString],
    ) -> Result<Launched, GameFailure> {
        self.table().room(self.limits.games)?;
        let StartedGame { game, opening } =
            GameClient::start(binary, args, &self.source, self.limits).await?;
        let own = Output::fingerprint();
        if opening.fingerprint != own {
            game.stop().await;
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
                game.stop().await;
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
    pub(crate) async fn stop(
        &self,
        handle: Option<GameHandle>,
    ) -> Result<GameStopped, GameFailure> {
        let (handle, game) = {
            let mut table = self.table();
            let handle = chosen(&table.games, handle)?;
            let game = table.games.remove(&handle).expect("the game it chose");
            (handle, game)
        };
        let status = game.stop().await.status;
        Ok(GameStopped { handle, status })
    }

    /// Stops every game at once, as this server stops (02-engine-core.md, A game stops as its
    /// console's input ends), so the stop of all takes the patience of one.
    pub(crate) async fn stop_all(&self) {
        let games = mem::take(&mut self.table().games);
        let mut stops = JoinSet::new();
        for game in games.into_values() {
            stops.spawn(async move {
                game.stop().await;
            });
        }
        while let Some(stopped) = stops.join_next().await {
            stopped.expect("no stop panics");
        }
    }

    fn table(&self) -> MutexGuard<'_, GameTable> {
        (self.table.lock()).expect("no code panics holding the table of games")
    }

    /// Builds both games in `profile` through its cargo alias, each line of its output into the
    /// log as it comes; a build that fails fails with its last lines, and one past
    /// [`Self::BUILD_WAIT`] is ended.
    async fn build(&self, profile: BuildProfile) -> Result<(), GameFailure> {
        let mut cargo = Command::new("cargo")
            .arg(profile.command())
            .current_dir(&self.source)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(GameFailure::Cargo)?;
        let line_len = self.limits.line_len;
        let mut output = LineReader::new(cargo.stdout.take().expect("a piped output"), line_len);
        let mut errors = LineReader::new(
            cargo.stderr.take().expect("a piped standard error"),
            line_len,
        );
        let mut tail = LineTail::new(Self::BUILD_TAIL);
        let built = async {
            while !(output.ended() && errors.ended()) {
                let line = tokio::select! {
                    line = output.next_or_never() => line,
                    line = errors.next_or_never() => line,
                };
                if let Some(line) = line.map_err(GameFailure::BuildOutput)? {
                    let line = String::from_utf8_lossy(line);
                    info!(%line, "the build of the games");
                    tail.push(&line);
                }
            }
            cargo.wait().await.map_err(GameFailure::Cargo)
        };
        let status = time::timeout(Self::BUILD_WAIT, built).await.map_err(|_| {
            GameFailure::BuildTime {
                waited: Self::BUILD_WAIT,
            }
        })??;
        if status.success() {
            return Ok(());
        }
        Err(GameFailure::Build {
            status: status.into(),
            tail: tail.text(),
        })
    }
}

impl GameTable {
    /// Fails when `most` games run.
    fn room(&self, most: usize) -> Result<(), GameFailure> {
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
