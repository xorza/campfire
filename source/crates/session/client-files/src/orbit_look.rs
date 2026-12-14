use campfire_math::Num;
use serde::{Deserialize, Serialize};

use crate::beam_look::BeamStrips;

/// A beam its unit draws from `height` metres above it down to it, of `strips` scaled across by
/// its unit's swell, as Zero Hour's `ParticleUplinkCannonUpdate` draws its laser from orbit to
/// its target, its width by its `LaserRadiusUpdate` (02-engine-core.md, A beam may fall from
/// orbit).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrbitLook {
    pub strips: BeamStrips,
    pub height: Num,
}
