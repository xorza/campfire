use campfire_common::DeclaredName;
use campfire_math::Num;
use serde::{Deserialize, Serialize};

/// A response of a unit type's `combat.responses`: the damage kinds it answers, the life their
/// damage takes from its `limit` before it applies its modifiers, the limit whole again once
/// `window_ms` passed with no such damage (streams-fire-and-poison.md, A type answers the damage
/// it takes).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResponseData {
    pub kinds: Vec<DeclaredName>,
    #[serde(default, skip_serializing_if = "ResponseData::is_zero")]
    pub limit: Num,
    #[serde(default, skip_serializing_if = "ResponseData::is_now")]
    pub window_ms: u64,
    pub modifiers: Vec<DeclaredName>,
}

impl ResponseData {
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's skip_serializing_if passes the field by reference"
    )]
    fn is_zero(limit: &Num) -> bool {
        *limit == Num::ZERO
    }

    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's skip_serializing_if passes the field by reference"
    )]
    const fn is_now(ms: &u64) -> bool {
        *ms == 0
    }
}
