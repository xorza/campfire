use campfire_sim::StableId;
use campfire_values::{ActionId, Allegiance, Rank};

use crate::lifetime::Hold;

/// Who applies a modifier: its source, none from the mode; the ability that applies it, at
/// `rank`, rank 1 with none; what holds it, a passive or an aura, an area or a player, or none
/// for an application of its own; and, of an application of its own, the allegiance it acts
/// for, its call's or its source's, which its instance keeps (04-capabilities/stats.md, A gone
/// source's side acts through the carrier).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Applier {
    pub(crate) source: Option<StableId>,
    pub(crate) action: Option<ActionId>,
    pub(crate) rank: Rank,
    pub(crate) hold: Option<Hold>,
    pub(crate) side: Option<Allegiance>,
}

impl Applier {
    /// An application of its own from `source`, for `side`, of no action, at rank 1, held by
    /// nothing.
    pub const fn own(source: Option<StableId>, side: Option<Allegiance>) -> Self {
        Self {
            source,
            action: None,
            rank: Rank::FIRST,
            hold: None,
            side,
        }
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use campfire_sim::StableId;
    use campfire_values::{ActionId, Rank};

    use crate::applier::Applier;
    use crate::lifetime::Hold;

    impl Applier {
        /// The mode's application, from no source, of no action, at rank 1, held by nothing.
        pub const MODE: Self = Self::own(None, None);

        /// An application from `source`, of no action, at rank 1, held by nothing.
        pub const fn from_unit(source: StableId) -> Self {
            Self {
                source: Some(source),
                ..Self::MODE
            }
        }

        /// The same application, by `action` at `rank`.
        #[must_use]
        pub const fn by(self, action: ActionId, rank: Rank) -> Self {
            Self {
                action: Some(action),
                rank,
                ..self
            }
        }

        /// The same application, held as a passive.
        #[must_use]
        pub const fn passive(self) -> Self {
            Self {
                hold: Some(Hold::Passive),
                ..self
            }
        }

        /// The same application, held as an aura holds it.
        #[must_use]
        pub const fn held(self) -> Self {
            Self {
                hold: Some(Hold::Held),
                ..self
            }
        }
    }
}
