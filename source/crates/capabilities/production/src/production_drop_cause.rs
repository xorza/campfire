/// Why an order of production is dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProductionDropCause {
    /// None of its units is one its player controls.
    NoUnit,
    /// A cancel of a train to a unit with no queue, or a place past its queue's end.
    NoEntry,
    /// A cancel of a build to a unit that is no living site.
    NoSite,
    /// A cancel whose refund would carry an amount past the most it holds.
    NoRoom,
    /// A rally to a unit that keeps none.
    NoRally,
    /// A rally to a unit its player's vision group does not see.
    Hidden,
    /// A sale of a unit of a type with none, of a site, or of a unit sold or dead.
    NoSale,
    /// A sale of a unit of a type its player is barred from selling (04-capabilities/actions.md,
    /// A player may be barred from an action).
    Barred,
}
