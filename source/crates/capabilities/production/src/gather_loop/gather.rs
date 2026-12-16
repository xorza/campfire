use campfire_math::Distance;
use campfire_names::Filters;

use crate::gather_spec::GatherSpec;

/// A worker's gather: its action's spec, its filters of nodes, its range, and its time in ticks.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Gather<'a> {
    pub(super) spec: &'a GatherSpec,
    pub(super) filter: &'a Filters,
    pub(super) range: Distance,
    pub(super) time: u64,
}
