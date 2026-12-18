/// What the die modules of an object leave of it as it dies: an object goes only by a module that
/// destroys it, and one of no module of the die interface by the default object's `DestroyDie`,
/// which the first of its own takes off (09-zero-hour.md, A dead building stands as rubble). The
/// later end of two wins.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum DieEnd {
    /// It holds none of its own, so the default one destroys it.
    #[default]
    Unsaid,
    /// Each of its own leaves it as it stands.
    Stays,
    /// One of its own drops or fells it, which then lies where it fell.
    Falls,
    /// One of its own destroys it.
    Destroyed,
}

/// The classes of the die interface, each module whose `getInterfaceMask` holds
/// `MODULEINTERFACE_DIE`, but the slow deaths and the contain modules, each with what its `onDie`
/// and its updates after it leave of its object.
const CLASSES: [(&str, DieEnd); 29] = [
    ("BridgeBehavior", DieEnd::Stays),
    ("BridgeTowerBehavior", DieEnd::Stays),
    ("BunkerBusterBehavior", DieEnd::Stays),
    ("CreateCrateDie", DieEnd::Stays),
    ("CreateObjectDie", DieEnd::Stays),
    ("CrushDie", DieEnd::Stays),
    ("DamDie", DieEnd::Stays),
    ("DestroyDie", DieEnd::Destroyed),
    ("EjectPilotDie", DieEnd::Stays),
    ("FireWeaponWhenDeadBehavior", DieEnd::Stays),
    ("FlightDeckBehavior", DieEnd::Stays),
    ("FXListDie", DieEnd::Stays),
    ("GenerateMinefieldBehavior", DieEnd::Stays),
    ("InstantDeathBehavior", DieEnd::Destroyed),
    ("KeepObjectDie", DieEnd::Stays),
    ("MinefieldBehavior", DieEnd::Destroyed),
    ("NeutronBlastBehavior", DieEnd::Stays),
    ("NeutronMissileUpdate", DieEnd::Stays),
    ("ParkingPlaceBehavior", DieEnd::Stays),
    ("ProductionUpdate", DieEnd::Stays),
    ("PropagandaTowerBehavior", DieEnd::Stays),
    ("RebuildHoleBehavior", DieEnd::Destroyed),
    ("RebuildHoleExposeDie", DieEnd::Stays),
    ("SpawnBehavior", DieEnd::Stays),
    ("SpecialPowerCompletionDie", DieEnd::Stays),
    ("StructureCollapseUpdate", DieEnd::Falls),
    ("StructureToppleUpdate", DieEnd::Falls),
    ("TechBuildingBehavior", DieEnd::Stays),
    ("UpgradeDie", DieEnd::Stays),
];

/// The classes of the die interface whose names end in one word, as `JetSlowDeathBehavior` and
/// `GarrisonContain`.
const FAMILIES: [(&str, DieEnd); 2] = [
    ("SlowDeathBehavior", DieEnd::Destroyed),
    ("Contain", DieEnd::Stays),
];

impl DieEnd {
    /// Takes the module of the class `class`, as an object's `Behavior` line names it; one of no
    /// die interface says nothing.
    pub(super) fn take(&mut self, class: &str) {
        let ends = |name: &str| {
            let at = class.len().checked_sub(name.len());
            at.and_then(|at| class.get(at..))
                .is_some_and(|end| end.eq_ignore_ascii_case(name))
        };
        let named = CLASSES
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(class))
            .or_else(|| FAMILIES.iter().find(|(name, _)| ends(name)));
        if let Some(&(_, end)) = named {
            *self = end.max(*self);
        }
    }
}
