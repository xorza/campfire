/// Why an order to a unit is dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderDropCause {
    /// None of its units is a living one its player controls that does not reset.
    NoUnit,
    /// A move, an attack-move, a waypoint, a scatter, a formation or a wander to a unit that does not
    /// walk.
    NoWalker,
    /// An attack whose target is no living enemy, or of a forced attack no living unit or point of
    /// the ground, that one of the unit's weapons selects.
    NoWeapon,
    /// A forced attack on its own unit.
    Itself,
    /// Its unit target is one its player's vision group does not see.
    Hidden,
    /// A slot's action that is not a cast, a train, or a gather at a unit.
    SlotKind,
    /// A build whose slot holds no build.
    NoBuild,
    /// A slot's action whose `when` its unit's tags do not pass (04-capabilities/actions.md, An
    /// action may need tags).
    Unusable,
    /// An action or a command its player is barred from (04-capabilities/actions.md, A player may
    /// be barred from an action).
    Barred,
    /// A waypoint past the most points a path holds (04-capabilities/control.md, A path holds 64
    /// points).
    PathFull,
    /// An order the mode gives no rule for, as a scatter in a mode of no `[scatter]`, a guard in
    /// one of no `[guard]`, a hunt in one of no `[hunt]` or a wander in one of no `[wander]`.
    NoRule,
    /// A hunt of a unit with no idle scan, whose filter of targets the hunt takes.
    NoScan,
    /// A guard or a hunt of a region past the map's.
    NoRegion,
    /// An order other than a move to a unit its player commands only by aims
    /// (04-capabilities/airfields.md, A unit may aim only).
    AimOnly,
    /// A beacon's place by a player that holds the most beacons its mode lets it, those it placed
    /// before in the tick among them (04-capabilities/control.md, Beacons).
    TooManyBeacons,
    /// A beacon's removal of a unit that is no beacon.
    NoBeacon,
}
