use campfire_geometry::MAX_BOUND;
use campfire_math::Num;
use serde::de::Error;
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::error::ProjectileDataError;

/// A projectile's `fall`, a free fall (04-capabilities/actions.md, A dropped bomb falls from rest):
/// from rest where it launches, it falls by `gravity` m/s², slowed by the air in proportion to its
/// speed so that it tends to its projectile's speed, until its height is below `end_height`
/// meters, or it meets the ground or a unit its `hits` selects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FreeFallData {
    pub(crate) gravity: Num,
    pub(crate) end_height: Num,
}

impl FreeFallData {
    /// A fall by `gravity` that ends below `end_height`; an error for a gravity of 0 or below or
    /// past `MAX_BOUND`, or an end height below 0 or past it.
    pub fn new(gravity: Num, end_height: Num) -> Result<Self, ProjectileDataError> {
        if gravity <= Num::ZERO || gravity > MAX_BOUND {
            return Err(ProjectileDataError::FallGravity);
        }
        if !(Num::ZERO..=MAX_BOUND).contains(&end_height) {
            return Err(ProjectileDataError::FallEnd);
        }
        Ok(Self {
            gravity,
            end_height,
        })
    }
}

/// Data is untrusted, so a fall `FreeFallData::new` refuses fails to read.
impl<'de> Deserialize<'de> for FreeFallData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fields {
            gravity: Num,
            #[serde(default)]
            end_height: Num,
        }
        let fields = Fields::deserialize(deserializer)?;
        Self::new(fields.gravity, fields.end_height).map_err(D::Error::custom)
    }
}

/// As data writes it, what `Deserialize` reads.
impl Serialize for FreeFallData {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("gravity", &self.gravity)?;
        if self.end_height != Num::ZERO {
            map.serialize_entry("end_height", &self.end_height)?;
        }
        map.end()
    }
}
