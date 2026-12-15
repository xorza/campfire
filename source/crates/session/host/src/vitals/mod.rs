//! An app's vitals: its frames' work, its sampler of each whole second into a ring of a minute, and
//! the log's sample of each period (02-engine-core.md, One sample a second, a ring of a minute).

pub(crate) mod frame_vitals;
pub(crate) mod process_vitals_lost;
pub(crate) mod vitals_period;
pub(crate) mod vitals_ring;
pub(crate) mod vitals_sample;
pub(crate) mod vitals_sampled;
pub(crate) mod vitals_sampler;
