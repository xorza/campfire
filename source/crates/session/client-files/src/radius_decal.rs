use std::num::NonZeroU32;

use campfire_math::{Distance, Num};
use campfire_values::PackagePath;
use serde::{Deserialize, Serialize};

use crate::error::RadiusDecalError;

/// A decal laid on the ground about a point (02-engine-core.md, A radius is a decal on the ground):
/// its texture, stretched over the square its radius bounds about the point; its color, none for
/// its owner's; and its opacity, which throbs from its low to its high and back along a sine of
/// its period, as `RadiusDecal::update` throbs it. A file's decal of an opacity past 0 to 1 fails
/// to read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RadiusDecalFields")]
pub struct RadiusDecal {
    texture: PackagePath,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    color: Option<[u8; 3]>,
    opacity: [Num; 2],
    throb_ms: NonZeroU32,
}

/// What a decal is made of, unchecked; `RadiusDecal::new` checks it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RadiusDecalFields {
    pub texture: PackagePath,
    #[serde(default)]
    pub color: Option<[u8; 3]>,
    pub opacity: [Num; 2],
    pub throb_ms: NonZeroU32,
}

/// A decal of a radius: a cursor's, or what a unit's attack shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SizedDecal {
    pub radius: Distance,
    pub decal: RadiusDecal,
}

impl RadiusDecal {
    /// The decal of `fields`: refused of an opacity below 0 or past 1.
    pub fn new(fields: RadiusDecalFields) -> Result<Self, RadiusDecalError> {
        let RadiusDecalFields {
            texture,
            color,
            opacity,
            throb_ms,
        } = fields;
        if opacity
            .iter()
            .any(|&opacity| opacity < Num::ZERO || opacity > Num::ONE)
        {
            return Err(RadiusDecalError::Opacity);
        }
        Ok(Self {
            texture,
            color,
            opacity,
            throb_ms,
        })
    }

    pub const fn texture(&self) -> &PackagePath {
        &self.texture
    }

    pub const fn color(&self) -> Option<[u8; 3]> {
        self.color
    }

    /// Its opacity at the low and the high of its throb.
    pub const fn opacity(&self) -> [Num; 2] {
        self.opacity
    }

    pub const fn throb_ms(&self) -> NonZeroU32 {
        self.throb_ms
    }
}

impl TryFrom<RadiusDecalFields> for RadiusDecal {
    type Error = RadiusDecalError;

    fn try_from(fields: RadiusDecalFields) -> Result<Self, RadiusDecalError> {
        Self::new(fields)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use campfire_codec::Toml;

    #[test]
    fn a_decal_reads_an_opacity_from_0_to_1() {
        let fields = |opacity: [Num; 2]| RadiusDecalFields {
            texture: PackagePath::parse("client/textures/guard.ktx2").unwrap(),
            color: Some([240, 240, 240]),
            opacity,
            throb_ms: NonZeroU32::new(1000).unwrap(),
        };
        let half = Num::HALF;
        let decal = RadiusDecal::new(fields([half, Num::ONE])).unwrap();
        assert_eq!(decal.opacity(), [half, Num::ONE]);
        assert_eq!(decal.color(), Some([240, 240, 240]));
        assert_eq!(
            Toml::parse::<RadiusDecal>(&Toml::write(&decal)).unwrap(),
            decal
        );
        // An opacity of none and one of all are the bounds; one past either is refused.
        assert!(RadiusDecal::new(fields([Num::ZERO, Num::ONE])).is_ok());
        let past = Num::ONE + Num::EPSILON;
        assert_eq!(
            RadiusDecal::new(fields([half, past])),
            Err(RadiusDecalError::Opacity)
        );
        assert_eq!(
            RadiusDecal::new(fields([-Num::EPSILON, half])),
            Err(RadiusDecalError::Opacity)
        );
        // A decal of no color reads as its owner's.
        let owners = "texture = \"client/textures/guard.ktx2\"\nopacity = [\"0.5\", \"1\"]\nthrob_ms = 500\n";
        assert_eq!(Toml::parse::<RadiusDecal>(owners).unwrap().color(), None);
    }
}
