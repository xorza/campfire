use campfire_common::Ticks;
use campfire_math::Num;
use campfire_values::{ActionId, Rank};
use serde::{Deserialize, Serialize};

use crate::run_end::RunEnd;

/// A run's drops as its call fixed them: `action` cast at `rank`, `count` times, the first `door`
/// after its aircraft comes within `reach` of its target, or `reach + early` while it closes in,
/// each next `every` after the last, `tries` new approaches at most, and how it `ends`
/// (04-capabilities/airfields.md, A drop is an action cast at the run's target).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct RunDrops {
    pub(crate) action: ActionId,
    pub(crate) rank: Rank,
    pub(crate) count: u32,
    pub(crate) every: Ticks,
    pub(crate) door: Ticks,
    pub(crate) reach: Num,
    pub(crate) early: Num,
    pub(crate) tries: u32,
    pub(crate) ends: RunEnd,
}
