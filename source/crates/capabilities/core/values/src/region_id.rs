use serde::{Deserialize, Serialize};

use crate::name_kind::{Article, NameKind, NameScope, Named};
use crate::names::NameId;

/// A region of the map, by its place among the map's markers of a region, whose marker's name
/// names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RegionId(u32);

impl NameId for RegionId {
    type Scope = ();
    const LIMIT: usize = 1 << u32::BITS;

    fn at(index: usize) -> Self {
        Self(u32::try_from(index).expect("regions fit u32"))
    }

    fn index(self) -> usize {
        self.0 as usize
    }
}

impl Named for RegionId {
    const NAMES: NameKind = NameKind::new("marker of a region", Article::A, NameScope::Match);
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::region_id::RegionId;

    impl RegionId {
        /// The region at `index` of the map's.
        pub const fn new(index: u32) -> Self {
            Self(index)
        }
    }
}
