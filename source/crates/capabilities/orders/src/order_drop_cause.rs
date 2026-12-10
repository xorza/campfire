/// Why an order to a unit is dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderDropCause {
    /// None of its units is a living one its player controls that does not reset.
    NoUnit,
    /// A move or an attack-move to a unit that does not walk.
    NoWalker,
    /// An attack whose target is no living enemy that one of the unit's weapons selects.
    NoWeapon,
    /// Its unit target is one its player's vision group does not see.
    Hidden,
    /// A slot's action that is not a cast, a train, or a gather at a unit.
    SlotKind,
    /// A build whose slot holds no build.
    NoBuild,
    /// A slot's action whose `when` its unit's tags do not pass (04-capabilities/actions.md, An
    /// action may need tags).
    Unusable,
}
