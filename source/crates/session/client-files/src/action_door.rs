use campfire_common::DeclaredName;
use serde::{Deserialize, Serialize};

/// A unit's first door, which its slot of `action` drives: it opens over `opening_ms` before the
/// slot is ready, stays open while the slot is ready and for `open_ms` from its use, and then
/// closes over `closing_ms`, as Zero Hour's `MissileLauncherBuildingUpdate` drives a silo's door
/// by its power's ready frame (superweapons.md, A door may follow its action's cooldown).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionDoor {
    pub action: DeclaredName,
    pub opening_ms: u32,
    pub open_ms: u32,
    pub closing_ms: u32,
}
