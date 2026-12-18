use serde::{Deserialize, Serialize};

use crate::hud_file::radar_mark::RadarMark;

/// How the minimap marks an attack on one of its player's units (02-engine-core.md, Radar events):
/// its mark round the unit, and no other attack marked, anywhere, until `quiet_ms` after it, as
/// Zero Hour's `tryEvent` throttles its attack's event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttackMark {
    pub mark: RadarMark,
    pub quiet_ms: u32,
}
