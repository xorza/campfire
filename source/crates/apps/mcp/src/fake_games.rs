//! The games the tests start: this binary, which plays a game's part on its standard streams
//! when a test starts it with a game's name.

use std::collections::BTreeMap;
use std::env;
use std::ffi::OsString;
use std::io::{self, BufRead, Write as _};
use std::path::PathBuf;
use std::process;
use std::thread;
use std::time::Duration;

use campfire_codec::Json;
use campfire_common::NamedEnum;
use campfire_console::{
    ConsoleAnswer, ConsoleAsk, FailedScriptCall, GameRole, Output, PlayerStatus, Reply, Request,
    RunStop, RunTo, ScriptFailureCount, SessionPhase, SessionStatus,
};

/// A game a test starts, by the part it plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, NamedEnum)]
pub(crate) enum FakeGame {
    /// Opens a console of another fingerprint.
    OfOtherTypes,
    /// Prints, as a dependency would, before its opening and between its replies of a status.
    Strays,
    /// Writes a line of no UTF-8 after its opening, then answers as `Strays`.
    WritesOtherBytes,
    /// Opens and answers nothing, to its input's end.
    IsSilent,
    /// Never opens its console, and ends with its input.
    NeverOpens,
    /// Reads no input, so its input's end does not stop it.
    IgnoresItsInput,
    /// Fails before it opens, as a game of a command line it refuses, naming the directory it
    /// runs in.
    FailsItsStart,
    /// Writes a line of 2,000 bytes after its opening.
    WritesALongLine,
    /// Answers a run of a count of ticks as run to the tick of that number, and takes no other
    /// request.
    RunsItsCount,
    /// Holds each run without an answer; its status counts, as its tick, the cancels that named a
    /// run it holds, or none before one, so the count holds whatever request reached it first.
    HoldsARun,
}

impl FakeGame {
    /// The test of this binary that plays the game its arguments name.
    const TEST: &str = "game_client::tests::a_fake_game_plays_its_part";

    /// The arguments by which the binary plays this game: its one test, then the game's name,
    /// which with the console's flag after it the harness takes as filters that match no test.
    pub(crate) fn args(self) -> Vec<OsString> {
        [Self::TEST, "--exact", "--nocapture", "--", self.name()]
            .map(OsString::from)
            .to_vec()
    }

    /// The game the arguments name, of a binary a test started with the console's flag.
    pub(crate) fn of_args() -> Option<Self> {
        let named = env::args().find_map(|arg| Self::named(&arg));
        named.filter(|_| env::args().any(|arg| arg == "--console"))
    }

    pub(crate) fn play(self) {
        match self {
            Self::OfOtherTypes => {
                println!(r#"{{"opening":{{"role":"server","fingerprint":1}}}}"#);
                requests().for_each(drop);
            }
            Self::Strays => {
                println!("a dependency's print");
                open();
                answer_statuses();
            }
            Self::WritesOtherBytes => {
                open();
                io::stdout().write_all(&[0xff, 0xfe, b'\n']).unwrap();
                answer_statuses();
            }
            Self::IsSilent => {
                open();
                requests().for_each(drop);
            }
            Self::NeverOpens => requests().for_each(drop),
            Self::IgnoresItsInput => {
                open();
                thread::sleep(STAY);
            }
            Self::FailsItsStart => {
                let dir = env::current_dir().unwrap();
                eprintln!("error: no such mode in {}", dir.display());
                process::exit(2);
            }
            Self::WritesALongLine => {
                open();
                println!("{}", "x".repeat(2000));
                requests().for_each(drop);
            }
            Self::RunsItsCount => {
                open();
                for request in requests() {
                    let ConsoleAsk::Run(run) = &request.ask else {
                        panic!("{request:?}");
                    };
                    let RunTo::Ticks(ticks) = run.to else {
                        panic!("{request:?}");
                    };
                    reply(&request, Some(ticks), ConsoleAnswer::Ran(RunStop::Reached));
                }
            }
            Self::HoldsARun => {
                open();
                let mut held = Vec::new();
                let mut cancelled = None;
                for request in requests() {
                    match &request.ask {
                        ConsoleAsk::Run(_) => held.push(request.id),
                        ConsoleAsk::Cancel(id) => {
                            if held.contains(id) {
                                cancelled = Some(cancelled.unwrap_or(0) + 1);
                            }
                        }
                        _ => {
                            let status = SessionStatus {
                                phase: SessionPhase::Lobby,
                                rate: None,
                                state_hash: None,
                                pace: None,
                                players: Vec::new(),
                                script_failures: ScriptFailureCount {
                                    count: 0,
                                    latest: None,
                                },
                            };
                            reply(&request, cancelled, ConsoleAnswer::Status(status));
                        }
                    }
                }
            }
        }
    }
}

/// How long a game that waits lives when nothing ends it.
const STAY: Duration = Duration::from_secs(60);

fn open() {
    println!("{}", Json::write(&Output::opening(GameRole::Server)));
}

/// The requests of the game's input, to its end.
fn requests() -> impl Iterator<Item = Request> {
    (io::stdin().lock().lines()).map(|line| Json::parse(&line.unwrap()).unwrap())
}

fn reply(request: &Request, tick: Option<u64>, answer: ConsoleAnswer) {
    let reply = Reply {
        id: request.id,
        tick,
        answer,
    };
    println!("{}", Json::write(&Output::Reply(reply)));
}

/// Answers each request with a status after tick 41, a stray line before each.
fn answer_statuses() {
    for request in requests() {
        println!("another print, between two replies");
        let status = SessionStatus {
            phase: SessionPhase::Running,
            rate: Some(30),
            state_hash: None,
            pace: None,
            players: vec![PlayerStatus {
                player_slot: 0,
                resources: BTreeMap::from([("gold".to_owned(), 7)]),
            }],
            script_failures: ScriptFailureCount {
                count: 1,
                latest: Some(FailedScriptCall {
                    tick: 3,
                    unit: None,
                    hook: "on_think".to_owned(),
                    error: "no".to_owned(),
                }),
            },
        };
        reply(&request, Some(41), ConsoleAnswer::Status(status));
    }
}

/// The binary that plays every game: the tests' own.
pub(crate) fn binary() -> PathBuf {
    env::current_exe().unwrap()
}
