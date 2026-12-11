use std::ffi::OsString;

use campfire_platform::{DebugSplit, ExecutableName, MoveBy};

use crate::bench_jobs::BenchJobs;
use crate::build_dirs::BuildDirs;
use crate::build_step::{BuildStep, StepVar, StepWork};
use crate::installed_targets::InstalledTargets;

/// Cargo's progress unsaid and each diagnostic on one line, so a step prints its diagnostics alone
/// (02-engine-core.md, The output is the record).
const QUIET: [&str; 2] = ["--quiet", "--message-format=short"];
/// Clippy's arguments after `--` are in each unit's fingerprint, so every lint passes the same
/// (02-engine-core.md, Every lint denies warnings).
const DENY: [&str; 3] = ["--", "-D", "warnings"];
/// What the lint of every target with every feature selects.
const EVERY_TARGET: [&str; 3] = ["--workspace", "--all-targets", "--all-features"];
/// The targets of other OSes a local gate lints where rustup holds them, as CI lints each on its
/// own runner.
const CROSS_LINTED: [&str; 1] = ["x86_64-pc-windows-gnu"];
/// The binaries a release ships.
const SHIPPED: [&str; 4] = [
    "campfire-client",
    "campfire-server",
    "campfire-verifier",
    "campfire-import",
];

/// The steps of each of the xtask's commands, each cargo command over the whole workspace in the
/// one shape of its lane (02-engine-core.md, One shape for each lane).
#[derive(Debug)]
pub(crate) struct Lanes<'d> {
    /// Whether CI runs the steps, which checks the format and the lockfile rather than writing
    /// them.
    pub(crate) ci: bool,
    pub(crate) dirs: &'d BuildDirs,
}

impl Lanes<'_> {
    /// The format, then the lint of every target with every feature; in CI, the lockfile first.
    pub(crate) fn check(&self) -> Vec<BuildStep> {
        let mut steps = Vec::from_iter(self.lockfile());
        steps.extend([self.fmt(), self.lint()]);
        steps
    }

    /// The generated files, then the tests, with `nextest`'s arguments.
    pub(crate) fn test(&self, nextest: &[OsString]) -> Vec<BuildStep> {
        vec![self.generate(), self.tests(nextest)]
    }

    /// Each package's index and the script API's reference, written by the tests that check them,
    /// which nextest's profile `generate` selects (02-engine-core.md, The generated files come
    /// first).
    pub(crate) fn generate(&self) -> BuildStep {
        let mut args = self.nextest();
        args.extend(words(["--profile", "generate"]));
        BuildStep::process("generate", "cargo", args).with_vars([StepVar {
            name: "CAMPFIRE_BLESS",
            value: "1",
        }])
    }

    /// Every check CI runs: in CI the lockfile, then the format, the lints, the shipped build's
    /// lint, `cross`, the tests, the LAN check and the build of every bench.
    pub(crate) fn gate(&self, cross: Vec<BuildStep>) -> Vec<BuildStep> {
        let mut steps = Vec::from_iter(self.lockfile());
        steps.extend([self.fmt(), self.lint(), self.ship()]);
        steps.extend(cross);
        steps.push(self.tests(&[]));
        steps.extend(self.lan());
        steps.push(self.benches());
        steps
    }

    /// The lint of every target with every feature for each target of another OS a local gate
    /// lints, or the step's skip where rustup does not hold it.
    pub(crate) fn cross(&self, installed: &InstalledTargets) -> Vec<BuildStep> {
        let step = |target: &str| {
            let name = format!("cross {target}");
            if !installed.holds(target) {
                return BuildStep {
                    name,
                    work: StepWork::Skipped {
                        reason: format!("rustup holds no {target}: `rustup target add {target}`"),
                    },
                };
            }
            let mut lint = words(EVERY_TARGET);
            lint.extend(words(["--target", target]));
            BuildStep::process(name, "cargo", self.clippy(lint))
        };
        CROSS_LINTED.into_iter().map(step).collect()
    }

    /// The build of the LAN check and the processes it starts, in one build, then the check, with
    /// its run root in the target directory.
    pub(crate) fn lan(&self) -> Vec<BuildStep> {
        let mut build = words(["lan-build"]);
        build.extend(words(QUIET));
        build.extend(self.lock());
        let target = &self.dirs.target;
        let check = target
            .join("debug")
            .join(ExecutableName::of("campfire-lan-check"));
        vec![
            BuildStep::process("lan-build", "cargo", build),
            BuildStep::process("lan", check, [target.join("lan-check").into()]),
        ]
    }

    /// The release build of the shipped binaries, then each binary's moves into
    /// `target/package`.
    pub(crate) fn package(&self) -> Vec<BuildStep> {
        let mut build = words(["build", "--release"]);
        for name in SHIPPED {
            build.extend(words(["--bin", name]));
        }
        build.extend(words(QUIET));
        build.extend(self.lock());
        let vars = DebugSplit::build_vars().iter().map(|var| StepVar {
            name: var.name,
            value: var.value,
        });
        let out = self.dirs.target.join("package");
        let release = self.dirs.target.join("release");
        let mut steps = vec![
            BuildStep::process("release", "cargo", build).with_vars(vars),
            BuildStep {
                name: "package".to_owned(),
                work: StepWork::MakeDir(out.clone()),
            },
        ];
        for name in SHIPPED {
            let built = release.join(ExecutableName::of(name));
            for split in DebugSplit::moves(name, &built, &out) {
                let step_name = format!("{} {name}", split.makes);
                steps.push(match split.by {
                    MoveBy::Tool { program, args } => BuildStep::process(step_name, program, args),
                    MoveBy::Copy { from, to } => BuildStep {
                        name: step_name,
                        work: StepWork::Copy { from, to },
                    },
                });
            }
        }
        steps
    }

    /// CI's first step, `lock`: the lockfile as the commit holds it. The `cargo run` that starts
    /// the xtask takes no `--locked` and writes a stale lockfile up to date, so each `--locked`
    /// step after it passes; this one fails then, and prints what changed. None on a local run,
    /// where cargo may write the lockfile (02-engine-core.md, The lockfile is checked inside the
    /// gate).
    fn lockfile(&self) -> Option<BuildStep> {
        self.ci.then(|| {
            let args = words(["diff", "--exit-code", "--", "Cargo.lock"]);
            BuildStep::process("lock", "git", args)
        })
    }

    /// `cargo fmt` of every member, which CI checks rather than writes.
    fn fmt(&self) -> BuildStep {
        let mut args = words(["fmt", "--all"]);
        if self.ci {
            args.push("--check".into());
        }
        BuildStep::process("fmt", "cargo", args)
    }

    /// The lint of every target with every feature.
    fn lint(&self) -> BuildStep {
        BuildStep::process("lint", "cargo", self.clippy(words(EVERY_TARGET)))
    }

    /// The lint of the build that ships: the default members, which leave out each member that
    /// unifies `internals`, with their default features.
    fn ship(&self) -> BuildStep {
        BuildStep::process("ship", "cargo", self.clippy(Vec::new()))
    }

    /// Clippy's lint of what `selection` selects, every crate's errors and every warning an error.
    fn clippy(&self, selection: Vec<OsString>) -> Vec<OsString> {
        let mut args = words(["clippy"]);
        args.extend(selection);
        args.extend(words(["--keep-going"]));
        args.extend(words(QUIET));
        args.extend(self.lock());
        args.extend(words(DENY));
        args
    }

    /// The tests with every feature, with `nextest`'s arguments.
    fn tests(&self, nextest: &[OsString]) -> BuildStep {
        let mut args = self.nextest();
        args.extend(nextest.iter().cloned());
        BuildStep::process("tests", "cargo", args)
    }

    /// The build of every bench target, which runs none: the dev profile and the tests' features
    /// build no unit the tests did not but the benches' own (02-engine-core.md, The gate builds
    /// every bench).
    fn benches(&self) -> BuildStep {
        let mut args = words(["build", "--workspace", "--bench", "*", "--all-features"]);
        args.extend(words(QUIET));
        args.extend(self.lock());
        BuildStep::process("benches", "cargo", args)
    }

    /// The bench profile's build and run of the benches of `crates`, each a crate with a
    /// `[[bench]]` and its own features, in `jobs` at once, with `criterion`'s arguments
    /// (02-engine-core.md, One selection for every run).
    pub(crate) fn bench_run(
        &self,
        crates: &[String],
        jobs: BenchJobs,
        criterion: &[OsString],
    ) -> BuildStep {
        let mut args = words(["bench"]);
        for name in crates {
            args.extend(words(["-p", name.as_str()]));
        }
        args.extend(words(["--bench", "*", "--jobs"]));
        args.push(jobs.get().to_string().into());
        args.extend(self.lock());
        args.push("--".into());
        args.extend(criterion.iter().cloned());
        BuildStep::process("benches", "cargo", args)
    }

    /// Nextest's run of every test with every feature, its build quiet and no line for a test
    /// still running, which no profile of nextest's configuration can say.
    fn nextest(&self) -> Vec<OsString> {
        let mut args = words(["nextest", "run", "--workspace", "--all-features"]);
        args.extend(words(["--cargo-quiet", "--show-progress", "none"]));
        args.extend(self.lock());
        args
    }

    /// `--locked` in CI, which builds the committed lockfile or fails.
    fn lock(&self) -> Vec<OsString> {
        if self.ci {
            words(["--locked"])
        } else {
            Vec::new()
        }
    }
}

/// Each of `words`, as an argument.
fn words<const N: usize>(words: [&str; N]) -> Vec<OsString> {
    words.into_iter().map(OsString::from).collect()
}

#[cfg(test)]
mod tests;
