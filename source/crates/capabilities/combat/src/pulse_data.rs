use campfire_common::DeclaredName;
use serde::{Deserialize, Serialize};

/// A pulse of a unit type's `combat.pulses`: the attack its unit fires at its own place whenever
/// the weapon is ready, from `delay_ms` after its spawn on (streams-fire-and-poison.md, A type may
/// fire at its place).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PulseData {
    pub weapon: DeclaredName,
    #[serde(default, skip_serializing_if = "PulseData::is_zero")]
    pub delay_ms: u64,
}

impl PulseData {
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's skip_serializing_if passes the field by reference"
    )]
    const fn is_zero(ms: &u64) -> bool {
        *ms == 0
    }
}
