use campfire_math::Num;
use campfire_values::Share;
use serde::{Deserialize, Serialize};

use crate::model_sink::ModelSink;

/// How a felled unit's drawing falls, about the level axis across the way its fall holds: from
/// upright at `velocity` radians a second for each metre a second of its feller's speed, its
/// speed growing by `acceleration` radians a second each second for each of those, until it
/// lies `angle` radians from upright, where it bounces back at `bounce` of its speed, and lies
/// still once that is below `rest` radians a second; then it sinks as `sink` says, its sink's
/// start its fall's. As Zero Hour's `ToppleUpdate` fells a tree (crush-and-topple.md, A dying
/// look may sink, collapse or fall).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToppleLook {
    pub velocity: Num,
    pub acceleration: Num,
    pub bounce: Share,
    pub rest: Num,
    pub angle: Num,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sink: Option<ModelSink>,
}
