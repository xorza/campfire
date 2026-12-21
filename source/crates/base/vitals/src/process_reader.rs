use std::fmt;
use std::io;

use crate::process_section::ProcessSection;
use crate::sample_window::SampleWindow;

/// What reads a process's own counts for its sampler: the port the sampler holds, so no crate
/// under an app links the OS's reading (02-engine-core.md, Four instruments, in a base crate).
pub trait ProcessReader: fmt::Debug + Send + Sync + 'static {
    /// Reads the counts, which the next takes count to; an error when the OS refused them.
    fn read(&mut self) -> io::Result<()>;

    /// What the process did in `window` up to the last read.
    fn take(&mut self, window: SampleWindow) -> ProcessSection;
}
