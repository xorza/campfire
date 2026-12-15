use campfire_log::{JsonText, LogEvent, LogLine};
use serde::Deserialize;
use tracing::info;

use crate::vitals::vitals_sample::VitalsSample;

/// An app's vitals over the log's period, under a target of their own, which a filter turns off
/// (02-engine-core.md, The log holds a sample each ten seconds).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(bound = "S: VitalsSample")]
pub struct VitalsSampled<S> {
    #[serde(deserialize_with = "LogLine::json")]
    pub sample: S,
}

impl<S: VitalsSample> VitalsSampled<S> {
    /// The target it logs at, which a filter names.
    pub const TARGET: &'static str = "campfire_vitals";
}

impl<S: VitalsSample> LogEvent for VitalsSampled<S> {
    const MESSAGE: &'static str = S::MESSAGE;

    fn log(&self) {
        info!(target: "campfire_vitals", sample = %JsonText(&self.sample), "{}", Self::MESSAGE);
    }
}

#[cfg(test)]
mod tests;
