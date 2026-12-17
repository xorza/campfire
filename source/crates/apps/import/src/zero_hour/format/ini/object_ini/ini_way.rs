use crate::zero_hour::format::ini::object_ini::ini_death::IniDeath;

/// A way of an object's death, as the import writes its type's ways and its look's: a slow death
/// of its, or, of a building of none that collapses, its collapse, which keeps it at every death
/// until it is under the ground (04-capabilities/combat.md, A death takes a way of its type).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum IniWay<'a> {
    Slow(&'a IniDeath),
    Collapse,
}
