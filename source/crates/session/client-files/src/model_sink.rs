use campfire_values::Speed;
use serde::{Deserialize, Serialize};

use crate::span_s::SpanS;

/// How a drawing sinks into the ground: from a delay the client draws in `delay` seconds after its
/// sink's start, down at `rate` metres a second, as Zero Hour's
/// `SlowDeathBehavior` sinks its object from its `SinkDelay` and a draw of its
/// `SinkDelayVariance` (12-client.md, A dying look may sink, collapse or fall).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelSink {
    pub delay: SpanS,
    pub rate: Speed,
}
