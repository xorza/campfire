use campfire_math::Num;
use campfire_values::PackagePath;
use serde::{Deserialize, Serialize};

/// A weapon's beam: the strips the client draws from the barrel its shot left to the unit or the
/// point it struck, following both, for `ms` milliseconds from the shot, as Zero Hour's
/// `LaserUpdate` draws its weapon's `LaserName` (projectiles-that-can-be-shot.md, A beam is a
/// look of its shot). Each layer is a strip of its texture facing the camera, of its width in
/// metres, its texels times its color added over what lies behind, as `W3DLaserDraw` draws each
/// of its lines with an additive shader; along the beam its texture repeats `tiles` times, and
/// it scrolls by `scroll` of its length a second from the shot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BeamLook {
    pub texture: PackagePath,
    pub layers: Vec<BeamLayer>,
    pub tiles: Num,
    pub scroll: Num,
    pub ms: u32,
}

/// A strip of a beam: its width in metres, and the color its texels are multiplied by, red,
/// green and blue, each from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BeamLayer {
    pub width: Num,
    pub color: [Num; 3],
}
