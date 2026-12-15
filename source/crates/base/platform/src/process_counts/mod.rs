use std::io;
use std::time::Duration;

use crate::os::{Native, ProcessSource};

/// The OS's own counts of the running process: `getrusage` with `/proc/self/statm` and
/// `/proc/self/io` on Linux, which stay open and are read again from their start; `getrusage` with
/// `proc_pid_rusage` on macOS; and `GetProcessMemoryInfo` with `GetProcessTimes` on Windows
/// (02-engine-core.md, The process's own counts from the OS). Its open opens the files, or reads
/// each call once, so an OS that refuses them fails the open rather than a sample.
#[derive(Debug)]
pub struct ProcessCounts {
    source: ProcessSource,
}

/// What the OS counted of the process: its resident memory now, and its totals since it started.
/// A count whose meaning an OS does not keep is `None`, as Windows counts its page faults soft and
/// hard together, and its IO of files, devices and the network together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessReading {
    pub resident_bytes: u64,
    pub user_time: Duration,
    pub system_time: Duration,
    pub faults: Option<PageFaults>,
    pub switches: Option<ContextSwitches>,
    pub storage: Option<StorageBytes>,
}

/// The page faults the process took: minor, of a page in memory, and major, of one read in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageFaults {
    pub minor: u64,
    pub major: u64,
}

/// The times the process's threads left their core: voluntary, as they waited, and involuntary,
/// as the scheduler took the core.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContextSwitches {
    pub voluntary: u64,
    pub involuntary: u64,
}

/// The bytes the process read from and wrote to storage, past the page cache.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StorageBytes {
    pub read: u64,
    pub written: u64,
}

impl ProcessCounts {
    pub fn open() -> io::Result<Self> {
        Ok(Self {
            source: Native::process_source()?,
        })
    }

    pub fn read(&mut self) -> io::Result<ProcessReading> {
        Native::read_process(&mut self.source)
    }
}

#[cfg(test)]
mod tests;
