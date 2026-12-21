use serde::{Deserialize, Serialize};

/// What the process did in a window: its heap's and its resident memory at the window's end, and
/// its counts' increases in it. A count its OS does not keep is `None`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessSection {
    pub heap_live_bytes: u64,
    pub allocations: u64,
    pub frees: u64,
    pub bytes_allocated: u64,
    pub warnings: u64,
    pub errors: u64,
    pub log_lines_lost: u64,
    pub resident_bytes: u64,
    pub user_time_ns: u64,
    pub system_time_ns: u64,
    pub minor_faults: Option<u64>,
    pub major_faults: Option<u64>,
    pub voluntary_switches: Option<u64>,
    pub involuntary_switches: Option<u64>,
    pub storage_read_bytes: Option<u64>,
    pub storage_written_bytes: Option<u64>,
}
