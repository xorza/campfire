use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_values::Number;
use serde::Deserialize;

/// A run's `dive`: each aircraft dives toward the ground from when it comes within `start` meters
/// of its target on the ground plane until it is within `end` meters of it, and, of a `strafe`,
/// strafes as it dives, as Zero Hour's `DeliverPayloadAIUpdate` dives from `DiveStartDistance` to
/// `DiveEndDistance` (04-capabilities/airfields.md, A run may dive and strafe).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiveData {
    pub start: Num,
    pub end: Num,
    #[serde(default)]
    pub strafe: Option<StrafeData>,
}

/// A dive's `strafe`: the aircraft casts `action`, an action of its package of the `drop` kind,
/// every `every_ms` as it dives, at its target plus `length` meters along its heading times the
/// share of its dive done, as `DeliverPayloadAIUpdate` fires its `StrafingWeaponSlot` at a point
/// that walks from its target as the dive goes on.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StrafeData {
    pub action: DeclaredName,
    pub every_ms: Number,
    pub length: Num,
}
