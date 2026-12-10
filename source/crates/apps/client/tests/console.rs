//! The client's console (02-engine-core.md, A game's console is its standard streams): started
//! with `--console stdio`, it opens with its fingerprint before it loads anything, so a client
//! that does not start says why over it.

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

use campfire_codec::Json;
use campfire_common::ExitStatus;
use campfire_console::{EventLevel, GameRole, Output};
use campfire_store::internals::TestDir;

#[test]
fn a_client_that_does_not_start_says_why_over_its_console() {
    // A local match of a mode whose directory does not exist: its load fails after the console
    // opened.
    assert_eq!(ExitStatus::Failure.code(), 1);
    let test_dir = TestDir::new();
    let mut client = Command::new(env!("CARGO_BIN_EXE_campfire-client"))
        .env("RUST_LOG", "warn")
        .env_remove("CAMPFIRE_LOG")
        .env_remove("CAMPFIRE_LOG_FILTER")
        .env_remove("CAMPFIRE_LOG_FILTER_EXTRA")
        .arg("--local")
        .arg("--data")
        .arg(test_dir.path("data"))
        .arg("--console")
        .arg("stdio")
        .arg(test_dir.path("no mode"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let out = BufReader::new(client.stdout.take().unwrap());
    let lines: Vec<Output> = out
        .lines()
        .map(|line| Json::parse(&line.unwrap()).unwrap())
        .collect();
    let [first, rest @ ..] = lines.as_slice() else {
        panic!("the client wrote no line");
    };
    assert_eq!(*first, Output::opening(GameRole::Client));
    let errors: Vec<_> = rest
        .iter()
        .filter_map(|line| match line {
            Output::Event(event) if event.level == EventLevel::Error => event.message.as_deref(),
            _ => None,
        })
        .collect();
    assert_eq!(errors, ["the client does not start"]);
    let status = client.wait().unwrap();
    assert_eq!(status.code(), Some(i32::from(ExitStatus::Failure.code())));
}
