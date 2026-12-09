use campfire_actions::LoadedAction;
use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, PerId};
use campfire_stats::ModifierBook;
use campfire_values::{ActionId, TypeScope, UnitType};

use crate::research_spec::ResearchSpec;
use crate::train_spec::TrainSpec;

/// What an action a queue holds makes, resolved at the load: a unit by a train, a modifier by a
/// research (04-capabilities/production.md, What a queue holds is one book of a sum type).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueuedSpec {
    Train(TrainSpec),
    Research(ResearchSpec),
}

impl PerId<ActionId> for QueuedSpec {
    const SCRIPTS_ONLY: bool = false;
}

impl QueuedSpec {
    /// What each train and each research makes, an entry for each and for no other action; an
    /// error for a unit type or a modifier its package does not have. A match with no stats holds
    /// no research, as its section needs them.
    pub fn book(cx: &BookCx<'_>) -> Result<ById<ActionId, Self>, BookError> {
        let modifiers = cx.book_if::<ModifierBook>()?;
        let mut book = ByIdBuilder::default();
        for action in LoadedAction::all(cx)? {
            let unit_type = |scope, name: &str| cx.type_named(scope, name);
            book.set_some(action.action, Self::of(&action, unit_type, modifiers)?);
        }
        Ok(book.build())
    }

    /// What `action` makes, when it is a train or a research, as `TrainSpec::of` and
    /// `ResearchSpec::of` resolve each.
    pub(crate) fn of(
        action: &LoadedAction<'_>,
        unit_type: impl Fn(TypeScope, &str) -> Option<UnitType>,
        modifiers: Option<&ModifierBook>,
    ) -> Result<Option<Self>, BookError> {
        if let Some(train) = TrainSpec::of(action, unit_type)? {
            return Ok(Some(Self::Train(train)));
        }
        Ok(ResearchSpec::of(action, modifiers)?.map(Self::Research))
    }

    pub const fn train(self) -> Option<TrainSpec> {
        match self {
            Self::Train(spec) => Some(spec),
            Self::Research(_) => None,
        }
    }

    pub const fn research(self) -> Option<ResearchSpec> {
        match self {
            Self::Research(spec) => Some(spec),
            Self::Train(_) => None,
        }
    }

    /// Whether it is a train that makes its unit at a place of its producer.
    pub const fn takes_place(self) -> bool {
        matches!(self, Self::Train(spec) if spec.at_place)
    }
}
