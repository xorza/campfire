use std::sync::Arc;

use campfire_vitals::LogCounts;
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::layer::{Context, Layer};

/// The layer that counts the log's events at Warn and at Error into the process's counts, whatever
/// the other layers' filters write (02-engine-core.md, The log counts its events by level).
#[derive(Debug)]
pub(crate) struct LogCountLayer(pub(crate) Arc<LogCounts>);

impl<S: Subscriber> Layer<S> for LogCountLayer {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        match *event.metadata().level() {
            Level::ERROR => self.0.errors.add(1),
            Level::WARN => self.0.warnings.add(1),
            _ => {}
        }
    }
}
