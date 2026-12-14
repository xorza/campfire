use std::env;
use std::time::Duration;

use campfire_console::{EventLevel, RunAsk, RunTo};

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

async fn start(fake: FakeGame, limits: GameLimits) -> Result<StartedGame, GameFailure> {
    let dir = env::current_dir().unwrap();
    GameClient::start(&fake_games::binary(), &fake.args(), &dir, limits).await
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

#[tokio::test(flavor = "current_thread")]
async fn a_game_that_never_opens_is_stopped_after_its_wait() {
    let limits = GameLimits {
        opening_wait: Duration::from_millis(50),
        ..GameLimits::DEFAULT
    };
    let started = start(FakeGame::NeverOpens, limits).await;
    let Err(GameFailure::NoOpening { waited, .. }) = started else {
        panic!("{started:?}");
    };
    assert_eq!(waited, Duration::from_millis(50));
}

#[tokio::test(flavor = "current_thread")]
async fn a_game_that_reads_no_input_takes_its_bound_of_requests_and_is_ended_by_the_os() {
    // A status's request is 24 bytes: one byte short, the game takes none.
    let limits = GameLimits {
        input_len: 23,
        ..IMPATIENT
    };
    let game = start(FakeGame::IgnoresItsInput, limits).await.unwrap().game;
    let busy = game.ask(ConsoleAsk::Status).await;
    assert!(
        matches!(busy, Err(GameFailure::Busy { waiting: 0 })),
        "{busy:?}"
    );
    // A stop closes the input, which a call after it finds closed, then waits and ends the game.
    let (end, asked) = tokio::join!(game.stop(), game.ask(ConsoleAsk::Status));
    assert!(matches!(asked, Err(GameFailure::NoInput)), "{asked:?}");
    assert!(was_killed(end.status), "{end:?}");
    // The game's end is its answer from then on.
    assert_eq!(game.stop().await.status, end.status);
    let exited = game.ask(ConsoleAsk::Status).await;
    assert!(
        matches!(exited, Err(GameFailure::Exited { status, .. }) if status == end.status),
        "{exited:?}"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn a_game_holds_its_bound_of_calls_and_its_end_fails_them() {
    let limits = GameLimits {
        pending: 2,
        ..GameLimits::DEFAULT
    };
    let game = start(FakeGame::IsSilent, limits).await.unwrap().game;
    let third = async {
        let third = game.ask(ConsoleAsk::Status).await;
        let end = game.stop().await;
        assert_eq!(end.status, ProcessExit::Code(0));
        third
    };
    let (first, second, third) = tokio::join!(
        game.ask(ConsoleAsk::Status),
        game.ask(ConsoleAsk::Status),
        third
    );
    assert!(
        matches!(third, Err(GameFailure::Busy { waiting: 2 })),
        "{third:?}"
    );
    for held in [first, second] {
        assert!(
            matches!(
                held,
                Err(GameFailure::Exited {
                    status: ProcessExit::Code(0),
                    ..
                })
            ),
            "{held:?}"
        );
    }
}

#[tokio::test(flavor = "current_thread")]
async fn a_line_past_its_bound_ends_the_game_and_its_end_names_it() {
    let limits = GameLimits {
        line_len: 1024,
        ..IMPATIENT
    };
    let game = start(FakeGame::WritesALongLine, limits).await.unwrap().game;
    let exited = game.ask(ConsoleAsk::Status).await;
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
    let events = game.events(errors).await;
    assert_eq!(events.len(), 1);
    assert_eq!(
        events[0].message.as_deref(),
        Some("a line passed 1024 bytes")
    );
}

#[tokio::test(flavor = "current_thread")]
async fn a_cancelled_call_gives_up_its_reply_and_asks_the_game_to_end_its_run() {
    let game = start(FakeGame::HoldsARun, GameLimits::DEFAULT)
        .await
        .unwrap()
        .game;
    let run = ConsoleAsk::Run(RunAsk {
        to: RunTo::Tick(9),
        wall_seconds: None,
    });
    let cancelled = game.ask_until(run, future::ready(())).await;
    assert!(
        matches!(cancelled, Err(GameFailure::Cancelled)),
        "{cancelled:?}"
    );
    // The run was the game's first request, so its id is 1, which the cancel named.
    let status = game.ask(ConsoleAsk::Status).await.unwrap();
    assert_eq!(status.tick, Some(1));
    assert_eq!(game.stop().await.status, ProcessExit::Code(0));
}
