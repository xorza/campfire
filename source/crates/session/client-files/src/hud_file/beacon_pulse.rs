use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};

use crate::hud_file::radar_mark::RadarMark;

/// How the minimap marks each beacon its player sees (04-capabilities/control.md, Beacons): its
/// mark round the beacon, again each `every_ms` from when the client first holds it, as Zero Hour's
/// `BeaconClientUpdate` makes its radar's pulse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BeaconPulse {
    pub mark: RadarMark,
    pub every_ms: NonZeroU32,
}
