use std::num::NonZeroU32;

use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

/// A mark the minimap draws round a place (02-engine-core.md, Radar events): a triangle, each side
/// shading from the first color to the second, in sRGB and alpha; shown for `life_ms`, fading out
/// over its last `fade_ms`; its corners at `radius[0]` of the minimap's cells from the place,
/// shrinking at the pace that would end it at `shrink_ms`, to `radius[1]` at the least; and turning
/// once each `turn_ms`, as `spin` turns it, as Zero Hour's `W3DRadar` draws an event. A fade longer
/// than the mark's life fails to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct RadarMark {
    pub colors: [[u8; 4]; 2],
    pub life_ms: u32,
    pub fade_ms: u32,
    pub radius: [u16; 2],
    pub shrink_ms: NonZeroU32,
    pub turn_ms: NonZeroU32,
    pub spin: RadarSpin,
}

/// The way a mark turns on the minimap, whose rows go down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RadarSpin {
    Clockwise,
    Counterclockwise,
}

impl<'de> Deserialize<'de> for RadarMark {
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
            spin: RadarSpin,
        }
        let Fields {
            colors,
            life_ms,
            fade_ms,
            radius,
            shrink_ms,
            turn_ms,
            spin,
        } = Fields::deserialize(deserializer)?;
        if fade_ms > life_ms {
            return Err(D::Error::custom("a radar mark fades within its life"));
        }
        Ok(Self {
            colors,
            life_ms,
            fade_ms,
            radius,
            shrink_ms,
            turn_ms,
            spin,
        })
    }
}
