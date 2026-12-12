use campfire_math::Num;
use serde::{Deserialize, Serialize};

use crate::model_sink::ModelSink;

/// How a unit's drawing moves while its death keeps it: it sinks, or it collapses
/// (crush-and-topple.md, A dying look may sink, collapse or fall).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeathMotion {
    Sink(ModelSink),
    Collapse(Collapse),
}

/// A collapse: the drawing shudders on the ground plane, each `every` seconds to a place within
/// `shudder` metres of its own on each axis, and from a delay the client draws between `delay[0]`
/// and `delay[1]` seconds after its death drops at a speed that grows by `gravity` metres a second
/// each second, as Zero Hour's `StructureCollapseUpdate` collapses a building.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Collapse {
    pub delay: [Num; 2],
    pub gravity: Num,
    pub shudder: Num,
    pub every: Num,
}
