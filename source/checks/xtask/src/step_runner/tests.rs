use std::ffi::OsStr;
use std::panic;
use std::path::PathBuf;

use campfire_common::ExitStatus;
use campfire_store::internals::TestDir;

use crate::build_dirs::BuildDirs;
use crate::build_step::{BuildStep, StepVar, StepWork};
use crate::cargo_vars;
use crate::step_runner::StepRunner;

#[test]
fn a_process_starts_in_the_workspace_with_its_variables_and_the_resolved_target() {
    let step = BuildStep::process("tests", "cargo", ["nextest".into()]).with_vars([StepVar {
        name: "CAMPFIRE_BLESS",
        value: "1",
    }]);
    let StepWork::Process(process) = &step.work else {
        panic!("a process");
    };
    let set = |target: &str| {
        let dirs = BuildDirs {
            source: PathBuf::from("/w"),
            target: PathBuf::from(target),
        };
        let command = StepRunner {
            ci: false,
            dirs: &dirs,
        }
        .command(process);
        assert_eq!(command.get_current_dir(), Some(dirs.source.as_path()));
        assert_eq!(command.get_program(), "cargo");
        // The test's own run has the variables cargo sets for a package, each one removed.
        let removed: Vec<&OsStr> = (command.get_envs())
            .filter_map(|(name, value)| value.is_none().then_some(name))
            .collect();
        assert!(
            removed.contains(&OsStr::new("CARGO_MANIFEST_DIR")),
            "{removed:?}"
        );
        assert!(
            removed.iter().all(|name| cargo_vars::is_one(name)),
            "{removed:?}"
        );
        let mut set: Vec<(String, String)> = (command.get_envs())
            .filter_map(|(name, value)| {
                Some((name.to_str()?.to_owned(), value?.to_str()?.to_owned()))
            })
            .collect();
        set.sort_unstable();
        set
    };
    let pair = |name: &str, value: &str| (name.to_owned(), value.to_owned());
    for target in ["/w/target", "/elsewhere/t"] {
        assert_eq!(
            set(target),
            [
                pair("CAMPFIRE_BLESS", "1"),
                pair("CARGO_TARGET_DIR", target)
            ]
        );
    }
}

/// Each step's line by its name and outcome, its first two words, then the verdict whole.
fn outcomes(out: &[u8]) -> Vec<String> {
    let text = String::from_utf8(out.to_vec()).unwrap();
    let mut lines: Vec<&str> = text.lines().collect();
    let verdict = lines.pop().expect("a run ends on its verdict");
    let words = |line: &str| {
        line.split_whitespace()
            .take(2)
            .collect::<Vec<_>>()
            .join(" ")
    };
    let mut outcomes: Vec<String> = lines.into_iter().map(words).collect();
    outcomes.push(verdict.to_owned());
    outcomes
}

#[test]
fn a_local_run_stops_at_its_first_failure_and_ci_runs_on() {
    let test_dir = TestDir::new();
    test_dir.write("in.bin", [1, 2, 3]);
    let step = |name: &str, work| BuildStep {
        name: name.to_owned(),
        work,
    };
    let steps = [
        step(
            "skip",
            StepWork::Skipped {
                reason: "no target".to_owned(),
            },
        ),
        step("dir", StepWork::MakeDir(test_dir.path("out/deep"))),
        step(
            "copy",
            StepWork::Copy {
                from: test_dir.path("in.bin"),
                to: test_dir.path("out/deep/copied.bin"),
            },
        ),
        BuildStep::process("missing", test_dir.path("no-such-program"), []),
        // Cargo ends with status 1 on an argument it does not know.
        BuildStep::process("status", "cargo", ["--no-such-flag".into()]),
        step("late", StepWork::MakeDir(test_dir.path("late"))),
    ];
    let dirs = BuildDirs {
        source: test_dir.root().to_owned(),
        target: test_dir.path("target"),
    };
    let mut out = Vec::new();
    let local = StepRunner {
        ci: false,
        dirs: &dirs,
    };
    assert_eq!(local.run(&steps, &mut out), ExitStatus::Failure);
    assert_eq!(
        outcomes(&out),
        [
            "skip skipped",
            "dir ok",
            "copy ok",
            "missing FAIL",
            "FAIL: missing"
        ]
    );
    assert_eq!(test_dir.read("out/deep/copied.bin"), [1, 2, 3]);
    assert!(!test_dir.exists("late"));

    let mut out = Vec::new();
    let ci = StepRunner {
        ci: true,
        dirs: &dirs,
    };
    assert_eq!(ci.run(&steps, &mut out), ExitStatus::Failure);
    assert_eq!(
        outcomes(&out),
        [
            "skip skipped",
            "dir ok",
            "copy ok",
            "missing FAIL",
            "status FAIL",
            "late ok",
            "FAIL: missing, status"
        ]
    );
    let text = String::from_utf8(out).unwrap();
    let status = text.lines().nth(4).unwrap();
    assert!(status.ends_with(": 1"), "{status}");
    assert!(test_dir.exists("late"));

    let mut out = Vec::new();
    assert_eq!(local.run(&steps[..3], &mut out), ExitStatus::Success);
    assert_eq!(outcomes(&out), ["skip skipped", "dir ok", "copy ok", "ok"]);
    // Each outcome starts one column past the longest name, `skip`'s and `copy`'s of four.
    let text = String::from_utf8(out).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "skip skipped  no target");
    assert!(lines[1].starts_with("dir  ok "), "{text}");
    assert!(lines[2].starts_with("copy ok "), "{text}");
}

/// A step beside the others starts in its place and has its line once the steps after it end; a
/// local run that stops at a failure still waits for it, and one that does not start fails in its
/// place.
#[test]
fn a_step_beside_the_others_reports_once_they_end() {
    let test_dir = TestDir::new();
    let dirs = BuildDirs {
        source: test_dir.root().to_owned(),
        target: test_dir.path("target"),
    };
    let local = StepRunner {
        ci: false,
        dirs: &dirs,
    };
    let passes = || BuildStep::process("beside", "cargo", ["--version".into()]).beside();
    let fails = || BuildStep::process("beside", "cargo", ["--no-such-flag".into()]).beside();
    let dir = |name: &str| BuildStep {
        name: "dir".to_owned(),
        work: StepWork::MakeDir(test_dir.path(name)),
    };

    let mut out = Vec::new();
    let steps = [passes(), dir("a"), dir("b")];
    assert_eq!(local.run(&steps, &mut out), ExitStatus::Success);
    assert_eq!(outcomes(&out), ["dir ok", "dir ok", "beside ok", "ok"]);

    let mut out = Vec::new();
    let missing = BuildStep::process("missing", test_dir.path("no-such-program"), []);
    let steps = [fails(), missing, dir("late")];
    assert_eq!(local.run(&steps, &mut out), ExitStatus::Failure);
    assert_eq!(
        outcomes(&out),
        ["missing FAIL", "beside FAIL", "FAIL: missing, beside"]
    );
    assert!(!test_dir.exists("late"));

    let mut out = Vec::new();
    let unstarted = BuildStep::process("beside", test_dir.path("no-such-program"), []).beside();
    assert_eq!(
        local.run(&[unstarted, dir("c")], &mut out),
        ExitStatus::Failure
    );
    assert_eq!(outcomes(&out), ["beside FAIL", "FAIL: beside"]);
    assert!(!test_dir.exists("c"));
    // Only a process runs beside others.
    let made = panic::catch_unwind(|| dir("d").beside());
    assert!(made.is_err());
}
