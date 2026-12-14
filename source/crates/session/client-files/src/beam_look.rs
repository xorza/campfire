use campfire_math::Num;
use campfire_values::PackagePath;
use serde::{Deserialize, Serialize};

/// A weapon's beam: its strips, which the client draws from the barrel its shot left to the unit
/// or the point it struck, following both, for `ms` milliseconds from the shot, as Zero Hour's
/// `LaserUpdate` draws its weapon's `LaserName` (02-engine-core.md, A beam is a look of its
/// shot).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BeamLook {
    pub strips: BeamStrips,
    pub ms: u32,
}

/// The strips of a beam: each layer a strip of `texture` facing the camera, of its width in
/// metres, its texels times its color added over what lies behind, as `W3DLaserDraw` draws each
/// of its lines with an additive shader; along the beam its texture repeats by `tiles`, and it
/// scrolls by `scroll` of its length a second from the beam's start.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BeamStrips {
    pub texture: PackagePath,
    pub layers: Vec<BeamLayer>,
    pub tiles: BeamTiles,
    pub scroll: Num,
}

/// A strip of a beam: its width in metres, and the color its texels are multiplied by, red,
/// green and blue, each from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BeamLayer {
    pub width: Num,
    pub color: [Num; 3],
}

/// How often a beam's texture repeats along each strip: `along` times over its whole length, or
/// `by_width` times its length over the strip's width as drawn, times its texture's width over its
/// height, so its texels keep their shape at 1, as `W3DLaserDraw::doDrawModule` sets a tiled
/// line's factor (02-engine-core.md, A beam is a look of its shot).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum BeamTiles {
    Along(Num),
    ByWidth(Num),
}
