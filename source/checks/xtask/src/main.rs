//! The workspace's commands of several steps, which `cargo xtask` runs: `check`, `test`,
//! `generate`, `gate`, `lan`, `package` and `benches`, each a list of cargo commands over the whole workspace
//! and the programs they build (02-engine-core.md, An alias for one cargo command, a task for a
//! sequence). A command that cargo runs alone is an alias of `.cargo/config.toml`.

use std::env;
use std::io::{self, Write};
use std::process::ExitCode;

use campfire_common::{ErrorReport, ExitStatus};
use campfire_platform::AvailableMemory;
use clap::Parser;

use crate::bench_jobs::BenchJobs;
use crate::build_dirs::BuildDirs;
use crate::command_line::{Args, CommandLine};
use crate::error::CheckError;
use crate::installed_targets::InstalledTargets;
use crate::lanes::Lanes;
use crate::step_runner::StepRunner;

mod bench_jobs;
mod build_dirs;
mod build_step;
mod cargo_vars;
mod command_line;
mod error;
mod installed_targets;
mod lanes;
mod step_runner;

fn main() -> ExitCode {
    let line = match CommandLine::try_parse() {
        Ok(line) => line,
        Err(usage) => {
            usage.print().ok();
            let status = if usage.use_stderr() {
                ExitStatus::Usage
            } else {
                ExitStatus::Success
            };
            return ExitCode::from(status);
        }
    };
    // Every CI service sets `CI` (02-engine-core.md, CI is read from `CI`).
    let ci = env::var_os("CI").is_some();
    match run(line.args, ci) {
        Ok(status) => ExitCode::from(status),
        Err(error) => {
            writeln!(io::stderr(), "xtask: {}", ErrorReport::of(&error)).ok();
            ExitCode::from(ExitStatus::Failure)
        }
    }
}

/// Runs the steps of `args`' command, as CI runs them when `ci`.
fn run(args: Args, ci: bool) -> Result<ExitStatus, CheckError> {
    let dirs = BuildDirs::of_workspace()?;
    let lanes = Lanes { ci, dirs: &dirs };
    let steps = match args {
        Args::Check => lanes.check(),
        Args::Test { packages, nextest } => lanes.test(&packages, &nextest),
        Args::Generate => vec![lanes.generate(&[])],
        Args::Gate => {
            // CI lints each OS on its own runner (02-engine-core.md, One shape for each lane).
            let cross = if ci {
                Vec::new()
            } else {
                lanes.cross(&InstalledTargets::query(&dirs.source)?)
            };
            lanes.gate(cross)
        }
        Args::Lan => Vec::from(lanes.lan()),
        Args::Package => lanes.package(),
        Args::Benches { criterion } => {
            let available = AvailableMemory::bytes().map_err(CheckError::Memory)?;
            Vec::from(lanes.bench_run(&dirs.benched()?, BenchJobs::of(available), &criterion))
        }
    };
    let runner = StepRunner { ci, dirs: &dirs };
    Ok(runner.run(&steps, &mut io::stdout().lock()))
}
