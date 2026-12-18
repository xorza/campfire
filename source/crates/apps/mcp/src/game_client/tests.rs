use std::env;
use std::time::Duration;

use campfire_console::{EventLevel, RunAsk, RunTo};
use campfire_threads::ThreadName;
use campfire_threads::internals::Spin;

use crate::fake_games::{self, FakeGame};
use crate::process_exit::ProcessExit;

use super::*;

/// The limits of a test whose game the OS ends: a patience of 50 ms where the default takes
/// seconds. A game that must open, or end with its input, keeps the default's waits, which it
/// never reaches: a loaded machine starts a process, and ends one, slower than any short wait.
const IMPATIENT: GameLimits = GameLimits {
    patience: Duration::from_millis(50),
    ..GameLimits::DEFAULT
};

fn start(fake: FakeGame, limits: GameLimits) -> Result<StartedGame, GameFailure> {
    let dir = env::current_dir().unwrap();
    GameClient::start(
        &fake_games::binary(),
        &fake.args(),
        &dir,
        limits,
        &CallCancel::default(),
    )
}

/// The one test a fake game's process runs: with a game's name among its arguments it plays that
/// game, and as a test of its own it does nothing.
#[test]
fn a_fake_game_plays_its_part() {
    if let Some(fake) = FakeGame::of_args() {
        fake.play();
    }
}

/// Whether `status` is that of a process the OS ended: no code on Unix, 1 on Windows.
fn was_killed(status: ProcessExit) -> bool {
    matches!(status, ProcessExit::NoCode | ProcessExit::Code(1))
}

#[test]
fn a_game_that_never_opens_is_stopped_after_its_wait_or_its_cancel() {
    let limits = GameLimits {
        opening_wait: Duration::from_millis(50),
        ..GameLimits::DEFAULT
    };
    let started = start(FakeGame::NeverOpens, limits);
    let Err(GameFailure::NoOpening { waited, .. }) = started else {
        panic!("{started:?}");
    };
    assert_eq!(waited, Duration::from_millis(50));
    // A cancel before the opening stops the game at once, within the default's wait: it ends
    // with its input.
    let cancel = CallCancel::default();
    cancel.fire();
    let dir = env::current_dir().unwrap();
    let args = FakeGame::NeverOpens.args();
    let cancelled = GameClient::start(
        &fake_games::binary(),
        &args,
        &dir,
        GameLimits::DEFAULT,
        &cancel,
    );
    let Err(GameFailure::Exited { status, .. }) = cancelled else {
        panic!("{cancelled:?}");
    };
    assert_eq!(status, ProcessExit::Code(0));
}

#[test]
fn a_game_that_reads_no_input_takes_its_bound_of_requests_and_is_ended_by_the_os() {
    // A status's request is 24 bytes: one byte short, the game takes none.
    let limits = GameLimits {
        input_len: 23,
        ..IMPATIENT
    };
    let game = start(FakeGame::IgnoresItsInput, limits).unwrap().game;
    let busy = game.ask(ConsoleAsk::Status);
    assert!(
        matches!(busy, Err(GameFailure::Busy { waiting: 0 })),
        "{busy:?}"
    );
    // A stop closes the input, which a call after it finds closed, then waits and ends the game.
    let stopping = game.stopping();
    let asked = game.ask(ConsoleAsk::Status);
    assert!(matches!(asked, Err(GameFailure::NoInput)), "{asked:?}");
    let end = stopping.recv().unwrap();
    assert!(was_killed(end.status), "{end:?}");
    // The game's end is its answer from then on.
    assert_eq!(game.stop().status, end.status);
    let exited = game.ask(ConsoleAsk::Status);
    assert!(
        matches!(exited, Err(GameFailure::Exited { status, .. }) if status == end.status),
        "{exited:?}"
    );
}

#[test]
fn a_game_holds_its_bound_of_calls_and_its_end_fails_them() {
    let limits = GameLimits {
        pending: 2,
        ..GameLimits::DEFAULT
    };
    let game = start(FakeGame::IsSilent, limits).unwrap().game;
    let first = game.asked(ConsoleAsk::Status).unwrap();
    let second = game.asked(ConsoleAsk::Status).unwrap();
    assert_eq!([first.id.0, second.id.0], [1, 2]);
    let third = game.asked(ConsoleAsk::Status);
    assert!(
        matches!(third, Err(GameFailure::Busy { waiting: 2 })),
        "{third:?}"
    );
    assert_eq!(game.stop().status, ProcessExit::Code(0));
    for held in [first, second] {
        let reply = held.reply.recv().unwrap();
        assert!(
            matches!(
                reply,
                Err(GameFailure::Exited {
                    status: ProcessExit::Code(0),
                    ..
                })
            ),
            "{reply:?}"
        );
    }
}

#[test]
fn a_line_past_its_bound_ends_the_game_and_its_end_names_it() {
    let limits = GameLimits {
        line_len: 1024,
        ..IMPATIENT
    };
    let game = start(FakeGame::WritesALongLine, limits).unwrap().game;
    let exited = game.ask(ConsoleAsk::Status);
    let Err(GameFailure::Exited { status, errors }) = exited else {
        panic!("{exited:?}");
    };
    assert!(was_killed(status), "{status:?}");
    assert_eq!(errors, "campfire_mcp: a line passed 1024 bytes");
    // The failure is an error of the game's log, which a read gives after its end too.
    let errors = EventFilter {
        level: EventLevel::Error,
        target: None,
        since_tick: None,
        limit: 9,
    };
    let events = game.events(errors);
    assert_eq!(events.len(), 1);
    assert_eq!(
        events[0].message.as_deref(),
        Some("a line passed 1024 bytes")
    );
}

#[test]
fn a_cancelled_call_gives_up_its_reply_and_asks_the_game_to_end_its_run() {
    let game = start(FakeGame::HoldsARun, GameLimits::DEFAULT)
        .unwrap()
        .game;
    let run = || {
        ConsoleAsk::Run(RunAsk {
            to: RunTo::Tick(9),
            wall_seconds: None,
        })
    };
    let cancel = CallCancel::default();
    cancel.fire();
    let cancelled = game.ask_until(run(), &cancel);
    assert!(
        matches!(cancelled, Err(GameFailure::Cancelled)),
        "{cancelled:?}"
    );
    // The run was the game's first request, so its id is 1, which the cancel named.
    assert_eq!(game.ask(ConsoleAsk::Status).unwrap().tick, Some(1));
    // A cancel that fires as the call waits ends it too: the run is the fourth request, after
    // the first, its cancel and the status.
    let cancel = Arc::new(CallCancel::default());
    let held = Worker::start(ThreadName::fixture("run"), {
        let (game, cancel) = (game.clone(), Arc::clone(&cancel));
        move || {
            let cancelled = game.ask_until(run(), &cancel);
            assert!(
                matches!(cancelled, Err(GameFailure::Cancelled)),
                "{cancelled:?}"
            );
        }
    });
    Spin::until("the run waits", || cancel.holding());
    cancel.fire();
    drop(held);
    let status = game.ask(ConsoleAsk::Status).unwrap();
    assert_eq!(status.tick, Some(4));
    assert_eq!(game.stop().status, ProcessExit::Code(0));
}
