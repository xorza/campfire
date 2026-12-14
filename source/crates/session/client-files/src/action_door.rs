use campfire_common::DeclaredName;
use serde::{Deserialize, Serialize};

/// What a unit's slot of `action` drives, `drives`: it opens over `opening_ms` up to `lead_ms`
/// before the slot is ready, stays open from then while the slot is ready and for `open_ms` from
/// its use, and then closes over `closing_ms`, as Zero Hour's `MissileLauncherBuildingUpdate`
/// drives a silo's door by its power's ready frame and `ParticleUplinkCannonUpdate` an uplink's
/// antenna (02-engine-core.md, A door may follow its action's cooldown).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionDoor {
    pub action: DeclaredName,
    pub drives: DoorDrive,
    pub lead_ms: u32,
    pub opening_ms: u32,
    pub open_ms: u32,
    pub closing_ms: u32,
}

/// What an action's door is to its unit's look: its first door, or its deploy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DoorDrive {
    FirstDoor,
    Deploy,
}
