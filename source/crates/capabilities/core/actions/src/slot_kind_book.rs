use std::sync::Arc;

use bevy_ecs::resource::Resource;
use campfire_declarations::{Book, BookCx, BookError};
use campfire_values::Names;

use crate::slot_kind::SlotKind;
use crate::slot_kinds::SlotKinds;

/// The mode's kinds of slot, which the `learn` order reads; none before a mode declares them.
/// Package data, not state. Its kinds are shared, as the script view keeps them across a batch.
#[derive(Resource, Debug, PartialEq, Eq)]
#[component(immutable)]
pub struct SlotKindBook(Arc<SlotKinds>);

impl SlotKindBook {
    /// The mode's `[[slots]]`, none when it gives none.
    pub fn build(cx: &BookCx<'_>) -> Result<Self, BookError> {
        let kinds = cx.mode_section::<SlotKinds>().cloned();
        Ok(Self(Arc::new(kinds.unwrap_or_default())))
    }

    /// The names of the mode's slot kinds, which the load resolves them by.
    pub(crate) fn name_table(cx: &BookCx<'_>) -> Result<Arc<Names<SlotKind>>, BookError> {
        Ok(Arc::clone(cx.book::<Self>()?.0.names()))
    }

    /// The mode's kinds of slot.
    pub fn kinds(&self) -> &SlotKinds {
        &self.0
    }

    /// The mode's kinds of slot, as a reader that keeps them across a batch shares them.
    pub(crate) const fn shared(&self) -> &Arc<SlotKinds> {
        &self.0
    }
}

impl Book for SlotKindBook {
    const SCRIPTS_ONLY: bool = false;
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use std::sync::Arc;

    use crate::slot_kind_book::SlotKindBook;
    use crate::slot_kinds::SlotKinds;

    impl SlotKindBook {
        /// The book of `kinds`, as a test that gives a mode's kinds of its own makes it.
        pub fn new(kinds: SlotKinds) -> Self {
            Self(Arc::new(kinds))
        }
    }
}
