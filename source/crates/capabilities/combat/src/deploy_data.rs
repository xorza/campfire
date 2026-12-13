use campfire_common::DeclaredName;
use serde::{Deserialize, Serialize};

/// A unit type's `combat.deploy`, which makes its unit deploy to attack: it starts no attack until
/// it stands deployed, unpacks over `unpack_ms` once its chosen weapon could start at its target
/// and it walks nowhere, packs over `pack_ms` once it must walk, and holds the modifier
/// `modifier` of its package from its unpack to the end of its pack, whose tags the mode makes
/// block moving, as Zero Hour's `DeployStyleAIUpdate` unpacks a unit in range and packs it to
/// move (04-capabilities/combat.md, A type may deploy to attack).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeployData {
    pub unpack_ms: u64,
    pub pack_ms: u64,
    pub modifier: DeclaredName,
}
