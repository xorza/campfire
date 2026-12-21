use std::path::{Path, PathBuf};

use campfire_platform::{DebugSplit, ExecutableName, MoveBy};
use campfire_store::InputFile;

use crate::bench_jobs::BenchJobs;
use crate::build_dirs::BuildDirs;
use crate::build_step::{BuildStep, StepPriority, StepProcess, StepVar, StepWork};
use crate::installed_targets::InstalledTargets;
use crate::lanes::{GENERATING, Lanes};

fn dirs() -> BuildDirs {
    BuildDirs {
        source: PathBuf::from("w"),
        target: PathBuf::from("w").join("target"),
        members: ["a", "b", "c", "d", "e"].map(str::to_owned).to_vec(),
    }
}

/// A step's program and each argument, as one line of text, those of processes at once parted by
/// ` & `, or its name alone for a step of no process.
fn line(step: &BuildStep) -> String {
    match &step.work {
        StepWork::Process(process) => process_line(process),
        StepWork::AtOnce(processes) => {
            let lines: Vec<String> = processes.iter().map(process_line).collect();
            lines.join(" & ")
        }
        _ => step.name.clone(),
    }
}

fn process_line(process: &StepProcess) -> String {
    let mut words = vec![process.program.to_string_lossy().into_owned()];
    words.extend(
        process
            .args
            .iter()
            .map(|a| a.to_string_lossy().into_owned()),
    );
    words.join(" ")
}

fn names(steps: &[BuildStep]) -> Vec<&str> {
    steps.iter().map(|step| step.name.as_str()).collect()
}

const LINT: &str = "cargo clippy --workspace --all-targets --all-features --keep-going --quiet \
                    --message-format=short";
const NEXTEST: &str =
    "cargo nextest run --workspace --all-features --cargo-quiet --show-progress none";

#[test]
fn a_check_formats_then_lints_and_ci_checks_the_format_and_the_lockfile() {
    let dirs = dirs();
    let local = Lanes {
        ci: false,
        dirs: &dirs,
    };
    let lines: Vec<String> = local.check().iter().map(line).collect();
    assert_eq!(
        lines,
        [
            // Five packages, four to a process.
            "cargo fmt -p a -p b -p c -p d & cargo fmt -p e".to_owned(),
            format!("{LINT} -- -D warnings")
        ]
    );
    let ci = Lanes {
        ci: true,
        dirs: &dirs,
    };
    let lines: Vec<String> = ci.check().iter().map(line).collect();
    assert_eq!(
        lines,
        [
            "git diff --exit-code -- Cargo.lock".to_owned(),
            "cargo fmt --all --check".to_owned(),
            format!("{LINT} --locked -- -D warnings")
        ]
    );
    assert_eq!(names(&ci.check()), ["lock", "fmt", "lint"]);
    assert_eq!(names(&local.check()), ["fmt", "lint"]);
}

#[test]
fn a_test_writes_the_generated_files_then_runs_the_tests_with_nextests_arguments() {
    let dirs = dirs();
    let lanes = Lanes {
        ci: false,
        dirs: &dirs,
    };
    let steps = lanes.test(&[], &["-E".into(), "test(swarm)".into()]);
    assert_eq!(names(&steps), ["generate", "tests"]);
    assert_eq!(line(&steps[0]), format!("{NEXTEST} --profile generate"));
    let StepWork::Process(generate) = &steps[0].work else {
        panic!("the generation is a process");
    };
    assert_eq!(
        generate.vars,
        [StepVar {
            name: "CAMPFIRE_BLESS",
            value: "1"
        }]
    );
    assert_eq!(line(&steps[1]), format!("{NEXTEST} -E test(swarm)"));
    let StepWork::Process(tests) = &steps[1].work else {
        panic!("the tests are a process");
    };
    assert!(tests.vars.is_empty());

    // Packages named build alone, with the two that write the generated files, each once, in
    // both steps, so the two build one selection.
    let narrowed = lanes.test(
        &[
            "campfire-import".to_owned(),
            "campfire-capabilities".to_owned(),
        ],
        &["-E".into(), "test(x)".into()],
    );
    let selection = "cargo nextest run -p campfire-import -p campfire-capabilities -p \
                     campfire-package-disk --all-features --cargo-quiet --show-progress none";
    assert_eq!(
        line(&narrowed[0]),
        format!("{selection} --profile generate")
    );
    assert_eq!(line(&narrowed[1]), format!("{selection} -E test(x)"));
    let one = lanes.test(&["campfire-import".to_owned()], &[]);
    assert_eq!(
        line(&one[1]),
        "cargo nextest run -p campfire-import -p campfire-package-disk -p campfire-capabilities \
         --all-features --cargo-quiet --show-progress none"
    );
}

/// The packages a narrowed run builds beside its own are those whose tests nextest's profile
/// `generate` selects, each named in its filter as `package(=name)`.
#[test]
fn the_generating_packages_are_those_of_nextests_profile_generate() {
    let config = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.config/nextest.toml");
    let text = InputFile::read_text(&config, 1 << 20).unwrap();
    let section = text
        .split("[profile.generate]")
        .nth(1)
        .expect("the profile");
    let filter = (section.lines())
        .find_map(|line| line.strip_prefix("default-filter = "))
        .expect("its filter");
    let named: Vec<&str> = (filter.split("package(=").skip(1))
        .map(|rest| rest.split(')').next().unwrap())
        .collect();
    assert_eq!(named, GENERATING);
}

#[test]
fn a_gate_runs_every_lane_and_lints_another_os_only_where_rustup_holds_it() {
    let dirs = dirs();
    let lanes = Lanes {
        ci: false,
        dirs: &dirs,
    };
    let held = InstalledTargets::of_list("x86_64-pc-windows-gnu\n");
    let steps = lanes.gate(lanes.cross(&held));
    assert_eq!(
        names(&steps),
        [
            "fmt",
            "lint",
            "tests",
            "ship",
            "bare",
            "cross x86_64-pc-windows-gnu"
        ]
    );
    // Every process of the gate runs in the background.
    assert!(
        (steps.iter())
            .filter(|step| matches!(step.work, StepWork::Process(_)))
            .all(|step| priority(step) == StepPriority::Background)
    );
    let lines: Vec<String> = steps.iter().map(line).collect();
    assert_eq!(lines[2], NEXTEST);
    assert_eq!(
        lines[3],
        "cargo clippy --keep-going --quiet --message-format=short -- -D warnings"
    );
    assert_eq!(
        lines[4],
        "cargo clippy -p campfire-values -p campfire-package-format -p campfire-package-disk \
         -p campfire-client-files --no-default-features --keep-going --quiet \
         --message-format=short -- -D warnings"
    );
    assert_eq!(
        lines[5],
        "cargo clippy --workspace --all-targets --all-features --target x86_64-pc-windows-gnu \
         --keep-going --quiet --message-format=short -- -D warnings"
    );

    // A target rustup does not hold is a skipped step, which says how to add it.
    let none = lanes.cross(&InstalledTargets::default());
    assert_eq!(names(&none), ["cross x86_64-pc-windows-gnu"]);
    assert_eq!(
        none[0].work,
        StepWork::Skipped {
            reason: "rustup holds no x86_64-pc-windows-gnu: `rustup target add \
                     x86_64-pc-windows-gnu`"
                .to_owned()
        }
    );
    // CI's gate takes no cross lint, starts with the lockfile's check and ends with the build of
    // the benches and the LAN check, which a local gate holds none of, and every cargo command
    // keeps the lockfile.
    let ci = Lanes {
        ci: true,
        dirs: &dirs,
    };
    let steps = ci.gate(Vec::new());
    assert_eq!(
        names(&steps),
        [
            "lock",
            "fmt",
            "lint",
            "tests",
            "ship",
            "bare",
            "benches",
            "lan-build",
            "lan"
        ]
    );
    assert_eq!(line(&steps[0]), "git diff --exit-code -- Cargo.lock");
    assert_eq!(
        line(&steps[6]),
        "cargo build --workspace --bench * --all-features --quiet --message-format=short --locked"
    );
    assert_eq!(
        line(&steps[7]),
        "cargo lan-build --quiet --message-format=short --locked"
    );
    let lan = PathBuf::from("w")
        .join("target")
        .join("debug")
        .join(ExecutableName::of("campfire-lan-check"));
    let run_root = PathBuf::from("w").join("target").join("lan-check");
    assert_eq!(
        line(&steps[8]),
        format!("{} {}", lan.display(), run_root.display())
    );
    for step in steps.iter().filter(|step| line(step).starts_with("cargo ")) {
        let text = line(step);
        assert_eq!(text.contains("--locked"), step.name != "fmt", "{text}");
    }
}

#[test]
fn a_package_builds_the_release_then_makes_its_directory_and_splits_each_binary() {
    let dirs = dirs();
    let lanes = Lanes {
        ci: false,
        dirs: &dirs,
    };
    let steps = lanes.package();
    assert_eq!(
        line(&steps[0]),
        "cargo build --release --bin campfire-client --bin campfire-server --bin \
         campfire-verifier --bin campfire-import --quiet --message-format=short"
    );
    let StepWork::Process(release) = &steps[0].work else {
        panic!("the release build is a process");
    };
    let vars: Vec<(&str, &str)> = release.vars.iter().map(|v| (v.name, v.value)).collect();
    let split: Vec<(&str, &str)> = (DebugSplit::build_vars().iter())
        .map(|v| (v.name, v.value))
        .collect();
    assert_eq!(vars, split);
    let out = PathBuf::from("w").join("target").join("package");
    assert_eq!(steps[1].work, StepWork::MakeDir(out.clone()));
    // Each binary's moves, as the platform gives them, in the shipped binaries' order.
    let release_dir = PathBuf::from("w").join("target").join("release");
    let mut expected = Vec::new();
    for name in [
        "campfire-client",
        "campfire-server",
        "campfire-verifier",
        "campfire-import",
    ] {
        let built = release_dir.join(ExecutableName::of(name));
        for split in DebugSplit::moves(name, &built, &out) {
            let work = match split.by {
                MoveBy::Tool { program, args } => BuildStep::process("", program, args).work,
                MoveBy::Copy { from, to } => StepWork::Copy { from, to },
            };
            expected.push((format!("{} {name}", split.makes), work));
        }
    }
    let moves: Vec<(String, StepWork)> = (steps[2..].iter())
        .map(|step| (step.name.clone(), step.work.clone()))
        .collect();
    assert_eq!(moves, expected);
    assert_eq!(moves.len(), 8);
}

/// A run of the benches builds each crate of a bench in the jobs the memory holds, in the
/// background, then runs them at the user's priority with the same selection, so the run builds
/// nothing, and hands criterion its arguments whole; in CI the lockfile is held.
#[test]
fn the_benches_build_their_crates_in_the_jobs_the_memory_holds() {
    let dirs = dirs();
    let crates = ["a".to_owned(), "b".to_owned()];
    let criterion = ["--exact".into(), "atomic/root/floor_wide".into()];
    for (ci, lock) in [(false, ""), (true, " --locked")] {
        let lanes = Lanes { ci, dirs: &dirs };
        let [build, run] = lanes.bench_run(&crates, BenchJobs::of(50 << 30), &criterion);
        let selection =
            format!("cargo bench -p a -p b --features internals --bench * --jobs 2{lock}");
        assert_eq!(build.name, "bench-build");
        assert_eq!(line(&build), format!("{selection} --no-run"));
        assert_eq!(priority(&build), StepPriority::Background);
        assert_eq!(run.name, "benches");
        assert_eq!(
            line(&run),
            format!("{selection} -- --exact atomic/root/floor_wide")
        );
        assert_eq!(priority(&run), StepPriority::Normal);
    }
}

/// The priority of `step`'s process.
fn priority(step: &BuildStep) -> StepPriority {
    let StepWork::Process(process) = &step.work else {
        panic!("{} runs no process", step.name);
    };
    process.priority
}
