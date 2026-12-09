use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use campfire_common::ErrorReport;
use campfire_store::OutputFile;
use tracing::error;

use crate::error::CheckError;
use crate::process::Process;
use crate::process_outcome::ProcessOutcome;

/// How often the check looks at the processes while it waits.
pub(crate) const POLL: Duration = Duration::from_millis(50);

/// The processes a run started, each by its role, and how each ended in whose place the check
/// started another. It is the one way a process of the check starts, so whatever way the run
/// ends, an error that returns early among them, each that still runs is stopped and waited for,
/// and no process outlives the check.
#[derive(Debug, Default)]
pub(crate) struct ProcessGroup {
    running: BTreeMap<Process, Child>,
    replaced: BTreeMap<Process, ProcessOutcome>,
}

impl ProcessGroup {
    /// Starts `command` as `process`, a role no other process of the group has had, in the run's
    /// directory `dir`, with no input and no output but its JSON log, its file there, and its
    /// standard error, a text file beside it. Its file filter is the binary's own, whatever the
    /// check's environment says, as the verdict reads its events.
    pub(crate) fn spawn(
        &mut self,
        process: Process,
        dir: &Path,
        command: &mut Command,
    ) -> Result<(), CheckError> {
        let text = dir.join(format!("{}.log", process.file_stem()));
        let text = OutputFile::stdio(&text).map_err(CheckError::TextLog)?;
        let child = command
            .current_dir(dir)
            .env("CAMPFIRE_LOG", process.log_path(dir))
            .env_remove("CAMPFIRE_LOG_FILTER")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(text)
            .spawn()
            .map_err(|error| CheckError::Start { process, error })?;
        self.hold(process, child);
        Ok(())
    }

    fn hold(&mut self, process: Process, child: Child) {
        debug_assert!(
            !self.running.contains_key(&process),
            "{process} starts once"
        );
        debug_assert!(
            !self.replaced.contains_key(&process),
            "{process} starts once"
        );
        self.running.insert(process, child);
    }

    /// How `process` ended; none while it runs.
    pub(crate) fn try_wait(
        &mut self,
        process: Process,
    ) -> Result<Option<ProcessOutcome>, CheckError> {
        let status = self
            .child(process)
            .try_wait()
            .map_err(|error| CheckError::Wait { process, error })?;
        Ok(status.map(ProcessOutcome::of))
    }

    /// Stops `process`, which overran the deadline.
    pub(crate) fn stop(&mut self, process: Process) -> Result<ProcessOutcome, CheckError> {
        stop(process, self.child(process))
    }

    /// Ends `old` and starts `command` as `new` in its place, in `dir`: `old` is killed, as a
    /// crash ends a process, and was stopped, but one that had ended by itself keeps the outcome
    /// it had, as a kill of a process that ended succeeds and says nothing of how it did.
    pub(crate) fn replace(
        &mut self,
        old: Process,
        new: Process,
        dir: &Path,
        command: &mut Command,
    ) -> Result<(), CheckError> {
        let outcome = if let Some(ended) = self.try_wait(old)? {
            ended
        } else {
            kill(old, self.child(old))?;
            ProcessOutcome::Stopped
        };
        self.running.remove(&old);
        self.replaced.insert(old, outcome);
        self.spawn(new, dir, command)
    }

    /// How each process ended, by its role, waiting until each did or `deadline` passed, when
    /// the check stops each that still runs; each it replaced ended as `replace` found it.
    pub(crate) fn wait(
        &mut self,
        deadline: Instant,
    ) -> Result<BTreeMap<Process, ProcessOutcome>, CheckError> {
        let mut outcomes = self.replaced.clone();
        let all = self.replaced.len() + self.running.len();
        while outcomes.len() < all && Instant::now() < deadline {
            for (&process, child) in &mut self.running {
                if outcomes.contains_key(&process) {
                    continue;
                }
                let status = child
                    .try_wait()
                    .map_err(|error| CheckError::Wait { process, error })?;
                if let Some(status) = status {
                    outcomes.insert(process, ProcessOutcome::of(status));
                }
            }
            thread::sleep(POLL);
        }
        for (&process, child) in &mut self.running {
            if let Entry::Vacant(outcome) = outcomes.entry(process) {
                outcome.insert(stop(process, child)?);
            }
        }
        Ok(outcomes)
    }

    /// Stops each process that still runs, and waits for it; how many it stopped. A process it
    /// cannot stop does not keep it from the others: the error is the first such process's.
    pub(crate) fn stop_all(&mut self) -> Result<usize, CheckError> {
        let mut stopped = 0;
        let mut failed = None;
        for (&process, child) in &mut self.running {
            let ended = child
                .try_wait()
                .map_err(|error| CheckError::Wait { process, error })
                .and_then(|status| match status {
                    Some(_) => Ok(false),
                    None => kill(process, child).map(|()| true),
                });
            match ended {
                Ok(true) => stopped += 1,
                Ok(false) => {}
                Err(error) => {
                    failed.get_or_insert(error);
                }
            }
        }
        failed.map_or(Ok(stopped), Err)
    }

    fn child(&mut self, process: Process) -> &mut Child {
        self.running
            .get_mut(&process)
            .unwrap_or_else(|| panic!("{process} runs in the group"))
    }
}

/// A process the check cannot stop is one the operating system refuses it, and a drop has no
/// caller to tell; the run's own error, if any, is the one it reports.
impl Drop for ProcessGroup {
    fn drop(&mut self) {
        if let Err(error) = self.stop_all() {
            error!(error = %ErrorReport::of(&error), "a process of the run could not be stopped");
        }
    }
}

/// Kills `child`, which overran the deadline.
fn stop(process: Process, child: &mut Child) -> Result<ProcessOutcome, CheckError> {
    kill(process, child)?;
    Ok(ProcessOutcome::Overran)
}

/// Kills `child`, as a crash ends a process, and waits for it.
fn kill(process: Process, child: &mut Child) -> Result<(), CheckError> {
    child
        .kill()
        .and_then(|()| child.wait())
        .map_err(|error| CheckError::Wait { process, error })?;
    Ok(())
}

#[cfg(test)]
mod tests;
