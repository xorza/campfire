use std::collections::BTreeMap;
use std::f32::consts::PI;

use campfire_math::Num;

use crate::zero_hour::format::game_float;
use crate::zero_hour::format::latin_1;
use crate::zero_hour::format::map::chunk_reader::ChunkReader;
use crate::zero_hour::format::map::error::MapReadError;
use crate::zero_hour::format::map::map_dict::{self, DictValue};
use crate::zero_hour::format::map::map_object::object_state::ObjectState;

pub(crate) mod object_state;

/// An object of a map's `ObjectsList`, as `WorldHeightMap::ParseObjectData` reads it: its
/// position, `z` above the ground, its angle in radians, its flags, its template's name, as
/// `handleNameChange` renames it before the game spawns it, the name scripts call it by, its
/// `objectName` in Latin-1, as the scripts' texts read, when it has one, whether its properties
/// make it a waypoint, and what else they give it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MapObject {
    pub(crate) position: [f32; 3],
    pub(crate) angle: f32,
    pub(crate) flags: u32,
    pub(crate) template: String,
    pub(crate) name: Option<String>,
    pub(crate) waypoint: Option<Waypoint>,
    /// The name of the team or the side it is placed on (`originalOwner`), empty for none.
    pub(crate) owner: String,
    pub(crate) state: ObjectState,
}

/// A waypoint's id, its name, empty when its properties give none, the labels of the paths it is
/// a point of, `waypointPathLabel1` to `waypointPathLabel3` in order, each that is not empty, and
/// whether a link from it links back (`TerrainLogic::addWaypoint`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Waypoint {
    pub(crate) id: i32,
    pub(crate) name: Vec<u8>,
    pub(crate) labels: Vec<Vec<u8>>,
    pub(crate) both_ways: bool,
}

/// An object placed on the game's ground: its `[x, y]`, its height above the ground, and its angle
/// in degrees, counter-clockwise seen from above, and in radians as the game normalizes it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ObjectPlace {
    pub(crate) ground: [Num; 2],
    pub(crate) height: Num,
    pub(crate) degrees: Num,
    pub(crate) radians: f32,
}

/// The templates `handleNameChange` renames, each matched of its case.
const RENAMED: [(&[u8], &[u8]); 2] = [
    (b"AmericaTankLeopard", b"AmericaTankCrusader"),
    (b"AmericaVehicleHumVee", b"AmericaVehicleHumvee"),
];

/// The flags of a road's or a bridge's ends, which the terrain draws and no object spawns from
/// (`FLAG_ROAD_FLAGS` and `FLAG_BRIDGE_FLAGS`).
const ROAD_OR_BRIDGE: u32 = 0x36;

/// The flags of a road's ends: its start, its end, a miter at the corner, a tight curve, read on
/// the start alone, and an alpha join to a road of another type (`FLAG_ROAD_POINT1`,
/// `FLAG_ROAD_POINT2`, `FLAG_ROAD_CORNER_ANGLED`, `FLAG_ROAD_CORNER_TIGHT` and `FLAG_ROAD_JOIN`).
const ROAD_START: u32 = 0x02;
const ROAD_END: u32 = 0x04;
const CORNER_ANGLED: u32 = 0x08;
const CORNER_TIGHT: u32 = 0x40;
const ROAD_JOIN: u32 = 0x80;

/// The flags of a drawn bridge's ends: its start, which the object after it ends
/// (`FLAG_BRIDGE_POINT1` and `FLAG_BRIDGE_POINT2`).
const BRIDGE_START: u32 = 0x10;
const BRIDGE_END: u32 = 0x20;

/// The heights past which the game drops an object as it reads it: −100 cells and 2,550 height
/// steps, each exact in `f32`.
const LOWEST: f32 = -1000.0;
const HIGHEST: f32 = 1593.75;

/// 180/π · 2⁹⁶, rounded to nearest: 57.29577951308232087679815481410…, within 2⁻⁹⁷ of exact.
const DEGREES_PER_RADIAN: u128 = 0x0039_4bb8_34c7_83ef_70c2_a5d4_dfd0;

/// The fraction bits of `DEGREES_PER_RADIAN`.
const DEGREES_BITS: i32 = 96;

impl MapObject {
    /// The object whose fields `body` holds, past `ParseObjectData`'s version 3; its
    /// dictionary's keys named by `names`.
    pub(crate) fn read(
        body: &mut ChunkReader<'_>,
        names: &BTreeMap<u32, &[u8]>,
    ) -> Result<Self, MapReadError> {
        let position = [body.cursor.f32()?, body.cursor.f32()?, body.cursor.f32()?];
        let angle = body.cursor.f32()?;
        let flags = body.cursor.u32()?;
        let template = body.text()?;
        let renamed = RENAMED.iter().find(|(old, _)| *old == template);
        let template = latin_1::text(renamed.map_or(template, |(_, new)| new));
        // A key set twice keeps its last value and type, as the game's `Dict` does; the object is
        // a waypoint when its `waypointID` is an integer.
        let mut id = None;
        let mut name = None;
        let mut object_name = None;
        let mut owner = None;
        let mut labels = [None; 3];
        let mut both_ways = false;
        let mut state = ObjectState::default();
        map_dict::read(body, names, |key, value| match (key, value) {
            (b"waypointID", DictValue::Int(value)) => id = Some(value),
            (b"waypointID", _) => id = None,
            (b"waypointName", DictValue::Text(value)) => name = Some(value),
            (b"waypointName", _) => name = None,
            (b"objectName", DictValue::Text(value)) => object_name = Some(value),
            (b"objectName", _) => object_name = None,
            (b"originalOwner", value) => owner = value.text(),
            (b"waypointPathLabel1", value) => labels[0] = value.text(),
            (b"waypointPathLabel2", value) => labels[1] = value.text(),
            (b"waypointPathLabel3", value) => labels[2] = value.text(),
            (b"waypointPathBiDirectional", value) => {
                both_ways = matches!(value, DictValue::Bool(true));
            }
            (key, value) => state.take(key, value),
        })?;
        Ok(Self {
            position,
            angle,
            flags,
            template,
            name: (object_name.filter(|name| !name.is_empty())).map(latin_1::text),
            owner: owner.map_or_else(String::new, latin_1::text),
            state,
            waypoint: id.map(|id| Waypoint {
                id,
                name: name.unwrap_or_default().to_vec(),
                labels: (labels.into_iter().flatten())
                    .filter(|label| !label.is_empty())
                    .map(<[u8]>::to_vec)
                    .collect(),
                both_ways,
            }),
        })
    }

    /// Whether the game keeps the object as it reads the map: its height is not past the
    /// bounds it checks, which a NaN never is.
    pub(crate) fn is_kept(&self) -> bool {
        let z = self.position[2];
        !(z < LOWEST || z > HIGHEST)
    }

    /// Whether it is a road's or a bridge's end, which the game draws as terrain.
    pub(crate) const fn is_road_or_bridge(&self) -> bool {
        self.flags & ROAD_OR_BRIDGE != 0
    }

    /// Whether it starts a drawn bridge, which the object after it ends.
    pub(crate) const fn is_bridge_start(&self) -> bool {
        self.flags & BRIDGE_START != 0
    }

    /// Whether it ends a drawn bridge, which the object before it starts.
    pub(crate) const fn is_bridge_end(&self) -> bool {
        self.flags & BRIDGE_END != 0
    }

    /// Whether it starts a road's segment, which the object after it ends.
    pub(crate) const fn is_road_start(&self) -> bool {
        self.flags & ROAD_START != 0
    }

    /// Whether it ends a road's segment, which the object before it starts.
    pub(crate) const fn is_road_end(&self) -> bool {
        self.flags & ROAD_END != 0
    }

    /// Whether the corner at it, as a road's end, is a miter, not a curve.
    pub(crate) const fn is_corner_angled(&self) -> bool {
        self.flags & CORNER_ANGLED != 0
    }

    /// Whether a curve at it, as a road's start, is tight.
    pub(crate) const fn is_corner_tight(&self) -> bool {
        self.flags & CORNER_TIGHT != 0
    }

    /// Whether it asks, as a road's end, for an alpha join to a road of another type.
    pub(crate) const fn is_road_join(&self) -> bool {
        self.flags & ROAD_JOIN != 0
    }

    /// Where it stands on the game's ground, its `x` east and `y` north, exactly; `None` for a
    /// coordinate no `Num` holds.
    pub(crate) fn ground(&self) -> Option<[Num; 2]> {
        let [x, y, _] = self.position.map(|axis| game_float::to_num(axis).ok());
        Some([x?, y?])
    }

    /// How it stands as a unit, of the game's frame: its ground point, its `z` up as its height,
    /// and its angle, turned from `x` towards `y`. `None` for a number no `Num` holds, or for an
    /// angle the game's own normalization never ends on. A waypoint takes its ground point alone,
    /// as the game reads neither its height nor its angle.
    pub(crate) fn placement(&self) -> Option<ObjectPlace> {
        let radians = Self::normalized(self.angle)?;
        Some(ObjectPlace {
            ground: self.ground()?,
            height: game_float::to_num(self.position[2]).ok()?,
            degrees: Self::degrees(radians)?,
            radians,
        })
    }

    /// The most turns an angle holds, where the game's own writers keep one within a turn: its
    /// normalization steps a turn at a time, about 10⁷ steps for an angle near 2²⁶
    /// (09-zero-hour.md, A size a file states has a named bound).
    const MOST_TURNS: f32 = 32.0;

    /// `angle` as the game's `normalizeAngle` gives it, in `f32` steps: a NaN as 0, and any other
    /// in (−π, π] by whole turns; `None` for one past `MOST_TURNS` either way, an infinite one
    /// among them.
    fn normalized(mut angle: f32) -> Option<f32> {
        // The source's `PI`, 3.14159265359f, is the `f32` nearest π, as `PI` is.
        let turn = 2.0 * PI;
        if angle.is_nan() {
            return Some(0.0);
        }
        if angle.abs() > Self::MOST_TURNS * turn {
            return None;
        }
        // Each step changes an angle this small, so both loops end.
        while angle > PI {
            angle -= turn;
        }
        while angle <= -PI {
            angle += turn;
        }
        Some(angle)
    }

    /// `angle` in radians as the game's `normalizeAngle` gives it, in degrees as `placement`
    /// gives an object's: the angle an object the game turns to it stands at.
    pub(crate) fn degrees_of(angle: f32) -> Option<Num> {
        Self::degrees(Self::normalized(angle)?)
    }

    /// `radians`, finite and within ±π, in degrees, rounded once to the nearest `Num`. The
    /// product with `DEGREES_PER_RADIAN` is within half the mantissa, below 2²³ units, of exact;
    /// the true value is irrational for any angle but 0, so it is never a tie, and `None` only
    /// when it lies within that error of one.
    fn degrees(radians: f32) -> Option<Num> {
        let bits = radians.to_bits();
        let exponent = i32::try_from((bits >> 23) & 0xFF).expect("eight bits");
        let fraction = bits & 0x7F_FFFF;
        let (mantissa, power) = if exponent == 0 {
            (fraction, -149)
        } else {
            (fraction | 0x80_0000, exponent - 150)
        };
        // Below 2⁻³¹ radians, the degrees are below 57.3 · 2⁻³¹, under half a `Num`'s step of
        // 2⁻²⁴.
        if mantissa == 0 || power <= -55 {
            return Some(Num::ZERO);
        }
        let product = u128::from(mantissa) * DEGREES_PER_RADIAN;
        let shift = u32::try_from(DEGREES_BITS - Num::FRAC_BITS.cast_signed() - power)
            .expect("a normalized angle's exponent is at most −22, so the shift is at least 94");
        let half = 1_u128 << (shift - 1);
        let rest = product & ((1 << shift) - 1);
        if rest.abs_diff(half) <= 1 << 23 {
            return None;
        }
        let rounded = (product >> shift) + u128::from(rest > half);
        let magnitude = i64::try_from(rounded).expect("degrees within ±180");
        Some(Num::from_bits(if radians < 0.0 {
            -magnitude
        } else {
            magnitude
        }))
    }
}

#[cfg(test)]
pub(crate) mod samples {
    use crate::zero_hour::format::map::chunk_reader::samples::ChunkWriter;

    /// An object's body as the game writes it: its position, angle, flags and template, and a
    /// dictionary of its waypoint's id and name when it has one, beside an initial health.
    pub(crate) fn object(
        writer: &mut ChunkWriter,
        position: [f32; 3],
        angle: f32,
        flags: u32,
        template: &str,
        waypoint: Option<(i32, &str)>,
    ) -> Vec<u8> {
        let mut entries = vec![writer.entry("objectInitialHealth", 1, &100_i32.to_le_bytes())];
        if let Some((id, name)) = waypoint {
            entries.push(writer.entry("waypointID", 1, &id.to_le_bytes()));
            entries.push(writer.entry("waypointName", 3, &ChunkWriter::text(name.as_bytes())));
        }
        body(position, angle, flags, template, &entries)
    }

    /// An object's body of these fields and dictionary `entries`.
    pub(crate) fn body(
        position: [f32; 3],
        angle: f32,
        flags: u32,
        template: &str,
        entries: &[Vec<u8>],
    ) -> Vec<u8> {
        let mut body = [position[0], position[1], position[2], angle]
            .map(f32::to_le_bytes)
            .concat();
        body.extend(flags.to_le_bytes());
        body.extend(ChunkWriter::text(template.as_bytes()));
        body.extend(u16::try_from(entries.len()).unwrap().to_le_bytes());
        body.extend(entries.concat());
        body
    }
}

#[cfg(test)]
mod tests;
