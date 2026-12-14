use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_values::Number;
use serde::Deserialize;

use crate::run_end::RunEnd;

/// A run's `drops`: each aircraft casts `action`, an action of its package of the `drop` kind,
/// at its target `count` times, the first `door_ms` after it comes within `reach` meters of its
/// target on the ground plane, a tick if none, or within `reach + early` while it closes in, and
/// each next `every_ms` after the last while it stays within reach; one that falls out of reach
/// with drops left approaches again, `tries` times at most; and once its drops are done, or it
/// gives up, it `ends` (04-capabilities/airfields.md, A drop is an action cast at the run's target;
/// 04-capabilities/airfields.md, A run tries again).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DropsData {
    pub action: DeclaredName,
    pub count: Number,
    pub every_ms: Number,
    #[serde(default)]
    pub door_ms: Option<Number>,
    pub reach: Num,
    #[serde(default)]
    pub early: Num,
    #[serde(default)]
    pub tries: Option<Number>,
    #[serde(default)]
    pub ends: RunEnd,
}
