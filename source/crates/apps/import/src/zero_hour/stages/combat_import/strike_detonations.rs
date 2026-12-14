use std::collections::BTreeSet;

/// The game's weapons the strikes' drops set off where they end, by their names, each once
/// (04-capabilities/combat.md, A detonation may go off at a point): those the missiles carry, of
/// no projectile, as `CombatImport::payload_id` converts them, and those whose own projectile an
/// orbit's shell flies, as `CombatImport::shell_id` converts them.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct StrikeDetonations<'a> {
    pub(crate) payloads: BTreeSet<&'a str>,
    pub(crate) shells: BTreeSet<&'a str>,
}
