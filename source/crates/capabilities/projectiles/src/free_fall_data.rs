use campfire_geometry::MAX_BOUND;
use campfire_math::Num;
use campfire_values::FilterData;
use serde::de::Error;
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::error::ProjectileDataError;

/// A projectile's `fall`, a free fall (04-capabilities/actions.md, A dropped bomb falls from rest):
/// from rest where it launches, it falls by `gravity` m/s², slowed by the air in proportion to its
/// speed so that it tends to its projectile's speed, or by its gravity alone of a `drag` of none,
/// until its height is below `end_height` meters, or below the top of a unit `over` selects that
/// it meets, or it meets the ground or a unit its `hits` selects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreeFallData {
    pub(crate) gravity: Num,
    pub(crate) end_height: Num,
    pub(crate) drag: FallDrag,
    pub(crate) over: Option<FilterData>,
}

/// What slows a fall: the air, toward its projectile's speed, or nothing, as Zero Hour's special
/// object falls with no airborne friction (09-zero-hour.md, A flier may drop a bomb).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FallDrag {
    #[default]
    Air,
    None,
}

impl FreeFallData {
    /// A fall by `gravity` that ends below `end_height`, slowed by the air, over no unit; an error
    /// for a gravity of 0 or below or past `MAX_BOUND`, or an end height below 0 or past it.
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
            drag: FallDrag::Air,
            over: None,
        })
    }

    /// It, slowed by `drag`.
    #[must_use]
    pub fn drag(self, drag: FallDrag) -> Self {
        Self { drag, ..self }
    }

    /// It, ending also below the top of a unit `over` selects that it meets
    /// (04-capabilities/actions.md, A fall may end over the structures under it).
    #[must_use]
    pub fn over(self, over: FilterData) -> Self {
        Self {
            over: Some(over),
            ..self
        }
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
            #[serde(default)]
            drag: FallDrag,
            #[serde(default)]
            over: Option<FilterData>,
        }
        let fields = Fields::deserialize(deserializer)?;
        let fall = Self::new(fields.gravity, fields.end_height).map_err(D::Error::custom)?;
        Ok(Self {
            drag: fields.drag,
            over: fields.over,
            ..fall
        })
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
        if self.drag != FallDrag::Air {
            map.serialize_entry("drag", &self.drag)?;
        }
        if let Some(over) = &self.over {
            map.serialize_entry("over", over)?;
        }
        map.end()
    }
}
