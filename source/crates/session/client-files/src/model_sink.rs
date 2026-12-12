use campfire_math::Num;
use serde::{Deserialize, Serialize};

/// How a drawing sinks into the ground: from a delay the client draws between `delay[0]` and
/// `delay[1]` seconds after its sink's start, down at `rate` metres a second, as Zero Hour's
/// `SlowDeathBehavior` sinks its object from its `SinkDelay` and a draw of its
/// `SinkDelayVariance` (crush-and-topple.md, A dying look may sink, collapse or fall).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelSink {
    pub delay: [Num; 2],
    pub rate: Num,
}
