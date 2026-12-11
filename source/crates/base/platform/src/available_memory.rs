use std::io;

use crate::os::Native;

/// The memory the OS can give new work without swapping: on Linux `MemAvailable` of
/// `/proc/meminfo`; on macOS the share of the physical memory `kern.memorystatus_level` gives,
/// the level its memory pressure reads; on Windows `ullAvailPhys` of `GlobalMemoryStatusEx`.
#[derive(Debug)]
pub struct AvailableMemory;

impl AvailableMemory {
    /// The bytes available now; an error when the OS's count cannot be read.
    pub fn bytes() -> io::Result<u64> {
        Native::available_memory()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_hosts_own_memory_reads_past_none_and_under_an_address_spaces_bytes() {
        let bytes = super::AvailableMemory::bytes().unwrap();
        assert!(bytes > 0);
        assert!(bytes < 1 << 48, "{bytes}");
    }
}
