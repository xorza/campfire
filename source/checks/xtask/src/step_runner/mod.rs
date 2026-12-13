use std::io::{self, Write};
use std::process::{self, Child, Command, Stdio};
use std::time::{Duration, Instant};

use campfire_common::{ErrorReport, ExitStatus};
use campfire_platform::Background;
use campfire_store::{DurableDir, DurableFile, InputFile};

use crate::build_dirs::BuildDirs;
use crate::build_step::{BuildStep, StepPace, StepPriority, StepProcess, StepWork};
use crate::cargo_vars;
use crate::error::StepError;

/// The most bytes a copied file may hold: a release binary or its PDB.
const COPIED_LEN_MAX: usize = 1 << 32;

/// Runs a command's steps in turn, or one beside those after it, each with one line of its
/// outcome and time, and a last line with the run's verdict.
#[derive(Debug)]
pub(crate) struct StepRunner<'d> {
    /// Whether CI runs the steps, which runs on past a failure so one run lists every failure; a
    /// local run stops at its first, whose fix comes first.
    pub(crate) ci: bool,
    /// The workspace's root, where each process starts, and its target directory.
    pub(crate) dirs: &'d BuildDirs,
}

/// How a step ended.
#[derive(Debug, PartialEq, Eq)]
enum StepEnd<'s> {
    Passed,
    /// For the reason the step gives.
    Skipped(&'s str),
    /// Its process ended with a failing status.
    Failed(process::ExitStatus),
}

impl StepRunner<'_> {
    /// Runs `steps`, writing each one's line and the verdict to `out`: success when every step
    /// passed or was skipped. A step beside the others has its line once the rest have ended, as
    /// a local run that stops at a failure still waits for it.
    pub(crate) fn run(&self, steps: &[BuildStep], out: &mut dyn Write) -> ExitStatus {
        let mut failed: Vec<&str> = Vec::new();
        // The names' column holds the longest, so each outcome stands under the one above it.
        let width = steps.iter().map(|step| step.name.len()).max().unwrap_or(0);
        let mut beside: Vec<(&BuildStep, Instant, Child)> = Vec::new();
        for step in steps {
            let start = Instant::now();
            let end = match &step.work {
                StepWork::Process(process) if process.pace == StepPace::Beside => {
                    match self.start(process) {
                        Ok(child) => {
                            beside.push((step, start, child));
                            continue;
                        }
                        Err(error) => Err(error),
                    }
                }
                _ => self.run_step(step),
            };
            if !Self::report(step, width, start, &end, out) {
                failed.push(&step.name);
                if !self.ci {
                    break;
                }
            }
        }
        for (step, start, mut child) in beside {
            let end = child.wait().map(StepEnd::of).map_err(StepError::Wait);
            if !Self::report(step, width, start, &end, out) {
                failed.push(&step.name);
            }
        }
        if failed.is_empty() {
            writeln!(out, "ok").ok();
            ExitStatus::Success
        } else {
            writeln!(out, "FAIL: {}", failed.join(", ")).ok();
            ExitStatus::Failure
        }
    }

    /// The command of `process`: in the workspace's root, with no input, cargo's variables of the
    /// xtask's run removed, the target directory the caller's cargo resolved, absolute, the
    /// process's own variables, and its priority.
    fn command(&self, process: &StepProcess) -> Command {
        let mut command = Command::new(&process.program);
        command
            .args(&process.args)
            .current_dir(&self.dirs.source)
            .stdin(Stdio::null());
        cargo_vars::remove(&mut command);
        command.env("CARGO_TARGET_DIR", &self.dirs.target);
        for var in &process.vars {
            command.env(var.name, var.value);
        }
        if process.priority == StepPriority::Background {
            Background::set(&mut command);
        }
        command
    }

    fn run_step<'s>(&self, step: &'s BuildStep) -> Result<StepEnd<'s>, StepError> {
        match &step.work {
            StepWork::Process(process) => self.run_process(process),
            StepWork::Copy { from, to } => {
                let mut input = InputFile::stream(from, COPIED_LEN_MAX).map_err(StepError::Read)?;
                DurableFile::write_with(to, &mut |output| io::copy(&mut input, output).map(drop))
                    .map_err(StepError::Write)?;
                Ok(StepEnd::Passed)
            }
            StepWork::MakeDir(dir) => {
                DurableDir::create_all(dir).map_err(StepError::Dir)?;
                Ok(StepEnd::Passed)
            }
            StepWork::Skipped { reason } => Ok(StepEnd::Skipped(reason)),
        }
    }

    /// Starts `process`, its output the xtask's own.
    fn start(&self, process: &StepProcess) -> Result<Child, StepError> {
        self.command(process).spawn().map_err(StepError::Start)
    }

    /// Runs `process` to its end.
    fn run_process(&self, process: &StepProcess) -> Result<StepEnd<'static>, StepError> {
        let status = self.start(process)?.wait().map_err(StepError::Wait)?;
        Ok(StepEnd::of(status))
    }

    /// Writes the line of `step`, started at `start`, which ended as `end`, its name in a column
    /// `width` wide; whether it passed or was skipped.
    fn report(
        step: &BuildStep,
        width: usize,
        start: Instant,
        end: &Result<StepEnd<'_>, StepError>,
        out: &mut dyn Write,
    ) -> bool {
        let line = match end {
            Ok(StepEnd::Passed) => line(&step.name, width, "ok", start.elapsed(), ""),
            Ok(StepEnd::Skipped(reason)) => format!("{:<width$} skipped  {reason}", step.name),
            Ok(StepEnd::Failed(status)) => line(
                &step.name,
                width,
                "FAIL",
                start.elapsed(),
                &status.to_string(),
            ),
            Err(error) => line(
                &step.name,
                width,
                "FAIL",
                start.elapsed(),
                &ErrorReport::of(error).to_string(),
            ),
        };
        writeln!(out, "{line}").ok();
        out.flush().ok();
        matches!(end, Ok(StepEnd::Passed | StepEnd::Skipped(_)))
    }
}

impl StepEnd<'_> {
    /// How a process that ended with `status` ended.
    fn of(status: process::ExitStatus) -> Self {
        if status.success() {
            Self::Passed
        } else {
            Self::Failed(status)
        }
    }
}

/// The line of the step `name`, in a column `width` wide: its outcome, its time and `detail`.
fn line(name: &str, width: usize, outcome: &str, time: Duration, detail: &str) -> String {
    let line = format!("{name:<width$} {outcome:<4} {:>7.1} s", time.as_secs_f64());
    if detail.is_empty() {
        line
    } else {
        format!("{line}  {detail}")
    }
}

#[cfg(test)]
mod tests;
