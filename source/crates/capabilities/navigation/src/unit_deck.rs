use campfire_sim::StableId;
use campfire_units::Deck;

/// A living unit's deck, by its unit's id (04-capabilities/navigation.md, Two kinds of deck).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct UnitDeck {
    pub(crate) id: StableId,
    pub(crate) deck: Deck,
}

/// What a change of the units' decks did to the deck layer: whether it opened a deck, and
/// whether it closed one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct DeckChange {
    pub(crate) opened: bool,
    pub(crate) closed: bool,
}
