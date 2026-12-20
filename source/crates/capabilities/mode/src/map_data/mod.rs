use std::collections::BTreeMap;

use campfire_common::DeclaredName;
use campfire_declarations::{
    PatchError, Patched, Section, SectionReaders, SectionTable, Sections, TableRead,
};
use campfire_geometry::{Bounds, Metric};
use campfire_math::{Num, Vec3};
use campfire_navigation::{MapPathsData, PathData, PathEnd};
use campfire_sim::Position;
use campfire_units::{BoundsData, GroundData, MapPoint, MapPointError, MetricData};
use serde::de::{DeserializeSeed, Error};
use serde::{Deserialize, Deserializer, Serialize};

use crate::error::ModeError;
use crate::map_player_data::MapPlayerData;
use crate::map_victory::MapVictory;
use crate::mode_data::ModeParam;
use crate::region_data::RegionData;
use crate::relation_data::RelationData;

/// One of the mode's maps, `map/<name>/map.toml`: the units placed on it from the start and its
/// markers, the players it declares and the relations of their teams, how its match ends, the
/// mode's own, and the sections of the modules that read the rest: its metric, its bounds, which
/// every map gives, how the sim reads its ground, its grids and its paths.
#[derive(Debug)]
pub struct MapData {
    /// The units that stand on the map from the start.
    pub units: Vec<PlacedUnitData>,
    pub markers: Vec<MarkerData>,
    /// The players a session on the map plays, in their player slots' order; none for a map whose
    /// session's host gives its players (campaign.md, A map declares its players).
    pub players: Vec<MapPlayerData>,
    /// How pairs of the mode's teams regard each other on the map, in place of the mode's
    /// relation of a pair it names.
    pub relations: Vec<RelationData>,
    pub victory: MapVictory,
    /// Its bounds among them, which its read checks.
    sections: Sections,
}

/// What reads a map's table, as serde's seed.
#[derive(Debug, Clone, Copy)]
pub struct MapSeed<'r>(&'r SectionReaders);

impl<'de> DeserializeSeed<'de> for MapSeed<'_> {
    type Value = MapData;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<MapData, D::Error> {
        let table = self.0.table(SectionTable::Map);
        let TableRead { sections, rest, .. } = table.deserialize(deserializer)?;
        if !sections.holds::<BoundsData>() {
            return Err(D::Error::missing_field(BoundsData::KEY));
        }
        let data: MapData = TableRead::own(rest)?;
        Ok(MapData { sections, ..data })
    }
}

/// A map's own keys as a tool writes them: each of `MapData`'s, but its sections, optional
/// (03-game-scripting.md, A section has a partial form).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub units: Option<Vec<PlacedUnitData>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub markers: Option<Vec<MarkerData>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub players: Option<Vec<MapPlayerData>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relations: Option<Vec<RelationData>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub victory: Option<MapVictory>,
}

impl Patched for MapData {
    type Patch = MapPatch;

    fn from_patch(patch: MapPatch) -> Result<Self, PatchError> {
        Ok(Self {
            units: patch.units.unwrap_or_default(),
            markers: patch.markers.unwrap_or_default(),
            players: patch.players.unwrap_or_default(),
            relations: patch.relations.unwrap_or_default(),
            victory: patch.victory.unwrap_or_default(),
            sections: Sections::default(),
        })
    }
}

impl<'de> Deserialize<'de> for MapData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::read_patch(deserializer)
    }
}

/// A unit that stands on the map from the start, of a team; turned by `angle` degrees if it has
/// a box body; `height` meters above the ground beneath `position`; on a path if it guards one, and
/// walking it from the end `from` names if it walks one; on the line of the map's `[[rails]]` of the
/// place `rail` if it is a railcar, behind the engine placed before it there
/// (04-capabilities/navigation.md, A map's railcars couple by their order); of the place among its
/// type's variations `variation` names, if it names one, else of one its spawn draws
/// (04-capabilities/00-overview.md, A placement may give its variation); and dead from the start
/// if `dead` says so (04-capabilities/00-overview.md, A placement may stand dead).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlacedUnitData {
    pub unit_type: DeclaredName,
    pub team: DeclaredName,
    pub position: MapPoint,
    #[serde(default, skip_serializing_if = "is_default")]
    pub angle: Num,
    #[serde(default, skip_serializing_if = "is_default")]
    pub height: Num,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<DeclaredName>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<PathEnd>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rail: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub variation: Option<u8>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub dead: bool,
    /// The name its map's scripts call it by, as an outside format names it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The place of its owner among the map's players, of its team; none for a unit of no owner.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner: Option<u32>,
    /// What the mode's scripts read of it, as a marker's
    /// (04-capabilities/00-overview.md, A placed unit may carry params).
    #[serde(default, skip_serializing_if = "is_default")]
    pub params: BTreeMap<DeclaredName, ModeParam>,
}

/// A named place of the map, which scripts read by its tags: a point, or the polygon of `region`,
/// with a team and params when it names them, such as a team's spawn, a camp or a trigger area. The
/// mode keeps which units stand in a region it `watched`s, so a script asks who came and who left
/// (04-capabilities/games.md, A watched region knows who came and who left).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarkerData {
    pub name: DeclaredName,
    pub tags: Vec<DeclaredName>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<MapPoint>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<RegionData>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub watched: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub team: Option<DeclaredName>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub params: BTreeMap<DeclaredName, ModeParam>,
}

impl MapData {
    /// What reads a map's table, its sections as `readers` register them; an error for a key
    /// neither the map nor a section reads, a value that is no value of its type, or a map without
    /// its bounds.
    pub const fn seed(readers: &SectionReaders) -> MapSeed<'_> {
        MapSeed(readers)
    }

    /// Its section `S`, if it gives it.
    pub fn section<S: Section>(&self) -> Option<&S> {
        debug_assert_eq!(S::TABLE, SectionTable::Map, "{}", S::KEY);
        self.sections.get()
    }

    /// Its sections, its bounds among them.
    pub const fn sections(&self) -> &Sections {
        &self.sections
    }

    /// How it measures distance: on the ground plane when it names no metric.
    pub fn metric(&self) -> Metric {
        self.section::<MetricData>()
            .map_or_else(Metric::default, |metric| metric.0)
    }

    pub fn bounds(&self) -> Bounds {
        self.section::<BoundsData>()
            .expect("a map gives its bounds, as its read checks")
            .0
    }

    /// How the sim reads its height grid, `map/<name>/heights.bin`, which a map of this section
    /// has.
    pub fn ground_data(&self) -> Option<GroundData> {
        self.section::<GroundData>().copied()
    }

    /// Its paths, in order.
    pub fn paths(&self) -> &[PathData] {
        self.section::<MapPathsData>()
            .map_or(&[], |paths| paths.0.as_slice())
    }

    /// The place of `point`; an error unless it fits the map's metric and lies within its
    /// bounds.
    pub(crate) fn position(&self, point: &MapPoint) -> Result<Vec3, ModeError> {
        point
            .place(self.metric(), self.bounds())
            .map_err(|error| match error {
                MapPointError::Shape => ModeError::PointShape,
                MapPointError::OutOfBounds => ModeError::OutOfBounds,
            })
    }

    /// Where a placed unit at `point` stands: on a planar map `height` above the ground, as a
    /// planar map measures on the ground plane and keeps a position's height for its client; an
    /// error for a height on a spatial map, whose points hold their own, and for one past the
    /// world's bound.
    pub fn placed_at(&self, point: &MapPoint, height: Num) -> Result<Vec3, ModeError> {
        let position = self.position(point)?;
        match self.metric() {
            _ if height == Num::ZERO => Ok(position),
            Metric::Spatial => Err(ModeError::SpatialHeight),
            Metric::Planar => {
                let placed = Vec3::new(position.x, height, position.z);
                Position::from(placed)
                    .within_bound()
                    .then_some(placed)
                    .ok_or(ModeError::OutOfBounds)
            }
        }
    }
}

/// Whether `value` is the value a map's read takes for a field left out.
fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use std::collections::BTreeMap;

    use campfire_common::DeclaredName;
    use campfire_declarations::{Section, SectionTable, Sections};
    use campfire_geometry::Bounds;
    use campfire_math::Num;
    use campfire_units::{BoundsData, MapPoint};

    use crate::map_data::{MapData, MarkerData, PlacedUnitData};
    use crate::map_victory::MapVictory;

    fn name(text: &str) -> DeclaredName {
        DeclaredName::new(text).unwrap()
    }

    impl MarkerData {
        /// A marker `marker` with `tags` at `point`, of no team, region or param.
        pub fn tagged(marker: &str, tags: &[&str], point: MapPoint) -> Self {
            Self {
                name: name(marker),
                tags: tags.iter().map(|&tag| name(tag)).collect(),
                position: Some(point),
                region: None,
                watched: false,
                team: None,
                params: BTreeMap::new(),
            }
        }
    }

    impl PlacedUnitData {
        /// A unit of `unit_type` and `team` at `point`, on no path.
        pub fn new(unit_type: &str, team: &str, point: MapPoint) -> Self {
            Self {
                unit_type: name(unit_type),
                team: name(team),
                position: point,
                angle: Num::ZERO,
                height: Num::ZERO,
                path: None,
                from: None,
                rail: None,
                variation: None,
                dead: false,
                name: None,
                owner: None,
                params: BTreeMap::new(),
            }
        }
    }

    impl MapData {
        /// A planar map of `bounds` and nothing more: no grid, path, unit or marker.
        pub fn planar(bounds: Bounds) -> Self {
            Self {
                units: Vec::new(),
                markers: Vec::new(),
                players: Vec::new(),
                relations: Vec::new(),
                victory: MapVictory::Mode,
                sections: Sections::default().with(BoundsData(bounds)),
            }
        }

        /// It with `section` too, in place of one of its type.
        #[must_use]
        pub fn with<S: Section>(self, section: S) -> Self {
            debug_assert_eq!(S::TABLE, SectionTable::Map, "{}", S::KEY);
            Self {
                sections: self.sections.with(section),
                ..self
            }
        }

        /// Its section `S`, which a test changes in place, if it gives it.
        pub fn section_mut<S: Section>(&mut self) -> Option<&mut S> {
            debug_assert_eq!(S::TABLE, SectionTable::Map, "{}", S::KEY);
            self.sections.get_mut()
        }
    }
}

#[cfg(test)]
mod tests;
