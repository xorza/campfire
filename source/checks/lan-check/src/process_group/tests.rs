use std::env;

use campfire_store::InputFile;
use campfire_store::internals::TestDir;

use super::*;

/// Set, the test `sleeps_when_asked` sleeps a minute: a process that runs on.
const SLEEP: &str = "CAMPFIRE_LAN_CHECK_SLEEP";
/// Far longer than a process of a test takes to start and end: a guard against a hang.
const GUARD: Duration = Duration::from_secs(10);

#[test]
fn sleeps_when_asked() {
    if env::var_os(SLEEP).is_some() {
        thread::sleep(Duration::from_secs(60));
    }
}

/// What a process the group started reads of its log's file and its file filter, said on its
/// standard error.
#[test]
fn says_its_log_variables() {
    eprintln!(
        "{:?} {:?}",
        env::var_os("CAMPFIRE_LOG"),
        env::var_os("CAMPFIRE_LOG_FILTER")
    );
}

/// This test binary, running the test `test` of this module alone, its output its own.
fn child(test: &str) -> Command {
    let mut command = Command::new(env::current_exe().unwrap());
    command.args([
        "--exact",
        &format!("process_group::tests::{test}"),
        "--nocapture",
    ]);
    command
}

/// This test binary, running `sleeps_when_asked` alone, which sleeps if `sleep`.
fn sleeper(sleep: bool) -> Command {
    let mut command = child("sleeps_when_asked");
    if sleep {
        command.env(SLEEP, "1");
    }
    command
}

/// Waits until `process` of `group` ended by itself; how it did.
fn ended(group: &mut ProcessGroup, process: Process) -> ProcessOutcome {
    let start = Instant::now();
    loop {
        if let Some(outcome) = group.try_wait(process).unwrap() {
            return outcome;
        }
        assert!(start.elapsed() < GUARD, "{process} ends");
        thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn a_group_stops_what_still_runs_and_leaves_what_ended() {
    let test_dir = TestDir::new();
    let dir = test_dir.root();
    let mut group = ProcessGroup::default();
    group
        .spawn(Process::Server, dir, &mut sleeper(true))
        .unwrap();
    group
        .spawn(Process::Local, dir, &mut sleeper(false))
        .unwrap();
    assert_eq!(ended(&mut group, Process::Local), ProcessOutcome::Succeeded);
    assert_eq!(group.try_wait(Process::Server).unwrap(), None);
    // One still runs: the group stops it, and waits for it; a second end stops none.
    assert_eq!(group.stop_all().unwrap(), 1);
    assert!(group.try_wait(Process::Server).unwrap().is_some());
    assert_eq!(group.stop_all().unwrap(), 0);
}

#[test]
fn a_replaced_process_was_stopped_unless_it_had_ended_by_itself() {
    let test_dir = TestDir::new();
    let dir = test_dir.root();
    let mut group = ProcessGroup::default();
    group
        .spawn(Process::Server, dir, &mut sleeper(true))
        .unwrap();
    group
        .spawn(Process::Bot(0), dir, &mut sleeper(false))
        .unwrap();
    group
        .spawn(Process::Local, dir, &mut sleeper(false))
        .unwrap();
    ended(&mut group, Process::Bot(0));
    let (again, rejoined) = (Process::ServerAgain, Process::Rejoined(0));
    group
        .replace(Process::Server, again, dir, &mut sleeper(true))
        .unwrap();
    group
        .replace(Process::Bot(0), rejoined, dir, &mut sleeper(true))
        .unwrap();
    // How each ended, by its role: the one replaced while it ran was stopped, the one replaced
    // after it ended by itself keeps its own end, each that ran on overran, and the one that
    // ended in time succeeded.
    ended(&mut group, Process::Local);
    let outcomes = group.wait(Instant::now() + POLL).unwrap();
    assert_eq!(
        outcomes.into_iter().collect::<Vec<_>>(),
        [
            (Process::Server, ProcessOutcome::Stopped),
            (again, ProcessOutcome::Overran),
            (Process::Bot(0), ProcessOutcome::Succeeded),
            (rejoined, ProcessOutcome::Overran),
            (Process::Local, ProcessOutcome::Succeeded),
        ]
    );
    // The wait stopped the two that ran on, so the group's end stops none.
    assert_eq!(group.stop_all().unwrap(), 0);
}

#[test]
fn a_process_starts_with_its_logs_in_its_directory_and_again_over_them() {
    let test_dir = TestDir::new();
    let dir = test_dir.root();
    let process = Process::Verifier;
    // The child says its log's file, the one of its role in the directory, and no file filter,
    // though the check's environment holds one; its standard error is its text log, which a
    // second start in the same directory writes again and does not add to.
    let said = format!("{:?} None\n", Some(process.log_path(dir).into_os_string()));
    for _ in 0..2 {
        let mut command = child("says_its_log_variables");
        command.env("CAMPFIRE_LOG_FILTER", "warn");
        let mut group = ProcessGroup::default();
        group.spawn(process, dir, &mut command).unwrap();
        let outcomes = group.wait(Instant::now() + GUARD).unwrap();
        assert_eq!(
            outcomes.into_iter().collect::<Vec<_>>(),
            [(process, ProcessOutcome::Succeeded)]
        );
        let text = InputFile::read(&dir.join("verifier.log"), 1 << 16).unwrap();
        assert_eq!(String::from_utf8(text).unwrap(), said);
    }
}
