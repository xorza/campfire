//! The process's own vitals, as the OS and its counting allocator count them: the reading of the
//! OS a sampler holds through `vitals`' `ProcessReader`, so no crate under an app links it
//! (02-engine-core.md, Four instruments, in a base crate).

mod process_vitals;

pub use crate::process_vitals::ProcessVitals;
