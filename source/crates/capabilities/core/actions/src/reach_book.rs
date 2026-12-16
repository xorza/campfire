use bevy_ecs::resource::Resource;
use campfire_declarations::{Book, BookCx, BookError};

use crate::mode_reach_data::ModeReachData;
use crate::reach_from::ReachFrom;

/// What the match measures each body's reach from, the mode's `[reach]`, from each body's edge for
/// a mode of none (04-capabilities/combat.md, A range may run between bounding circles). Package
/// data, not state.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
#[component(immutable)]
pub struct ReachBook(ReachFrom);

impl Book for ReachBook {
    const SCRIPTS_ONLY: bool = false;
}

impl ReachBook {
    /// The mode's `[reach]`.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "a book's builder may fail, as `Declarations::book` takes it; this one reads no other book"
    )]
    pub(crate) fn build(cx: &BookCx<'_>) -> Result<Self, BookError> {
        Ok(Self(
            cx.mode_section::<ModeReachData>()
                .map_or(ReachFrom::Edge, |data| data.from),
        ))
    }

    /// What a reach is measured from.
    pub const fn from(self) -> ReachFrom {
        self.0
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::reach_book::ReachBook;
    use crate::reach_from::ReachFrom;

    impl ReachBook {
        /// A book that measures from `from`, as a test sets a mode's `[reach]`.
        pub const fn of(from: ReachFrom) -> Self {
            Self(from)
        }
    }
}
