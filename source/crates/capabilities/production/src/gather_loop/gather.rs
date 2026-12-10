use campfire_math::Distance;
use campfire_names::Filter;

use crate::gather_spec::GatherSpec;

/// A worker's gather: its action's spec, its filter of nodes, its range, and its time in ticks.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Gather {
    pub(super) spec: GatherSpec,
    pub(super) filter: Filter,
    pub(super) range: Distance,
    pub(super) time: u64,
}
