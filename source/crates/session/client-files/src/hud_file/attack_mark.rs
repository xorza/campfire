use std::num::NonZeroU32;

use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

/// How the minimap marks an attack on one of its player's units (control-bar.md, Radar events): a
/// triangle round the unit, each side shading from the first color to the second, in sRGB and
/// alpha; shown for `life_ms`, fading out over its last `fade_ms`; its corners at `radius[0]` of
/// the minimap's cells from the unit, shrinking at the pace that would end it at `shrink_ms`, to
/// `radius[1]` at the least; turning clockwise once each `turn_ms`; and no other attack marked,
/// anywhere, until `quiet_ms` after it, as Zero Hour's `drawSingleGenericEvent` draws and
/// `tryEvent` throttles its attack's event. A fade longer than the mark's life fails to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct AttackMark {
    pub colors: [[u8; 4]; 2],
    pub life_ms: u32,
    pub fade_ms: u32,
    pub radius: [u16; 2],
    pub shrink_ms: NonZeroU32,
    pub turn_ms: NonZeroU32,
    pub quiet_ms: u32,
}

impl<'de> Deserialize<'de> for AttackMark {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fields {
            colors: [[u8; 4]; 2],
            life_ms: u32,
            fade_ms: u32,
            radius: [u16; 2],
            shrink_ms: NonZeroU32,
            turn_ms: NonZeroU32,
            quiet_ms: u32,
        }
        let Fields {
            colors,
            life_ms,
            fade_ms,
            radius,
            shrink_ms,
            turn_ms,
            quiet_ms,
        } = Fields::deserialize(deserializer)?;
        if fade_ms > life_ms {
            return Err(D::Error::custom("an attack's mark fades within its life"));
        }
        Ok(Self {
            colors,
            life_ms,
            fade_ms,
            radius,
            shrink_ms,
            turn_ms,
            quiet_ms,
        })
    }
}
