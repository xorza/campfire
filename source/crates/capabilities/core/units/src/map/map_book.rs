use std::sync::Arc;

use bevy_ecs::resource::Resource;
use campfire_declarations::{
    Book, BookAt, BookCx, BookError, BookPlace, Section, SectionTable, Sections,
};
use campfire_geometry::{Bounds, Metric};
use campfire_math::Vec3;
use campfire_script::{ApiVersion, Status};
use serde::{Deserialize, Serialize};

use crate::error::{GroundLoadError, MapPointError, PlayAreaError};
use crate::map::ground::Ground;
use crate::map::ground_data::GroundData;
use crate::map::height_grid::HeightGrid;
use crate::map::map_point::MapPoint;
use crate::map::map_space::MapSpace;

/// The map's space, its ground among it on a planar map, as the map gives it, its bounds, and the
/// play area within them, its bounds where it names none; the world's bounds and a flat ground
/// before a map names its own. Package data, not state: the match reads the ground as it stands
/// through `MatchGround`, which a building may lower (04-capabilities/00-overview.md, A building
/// flattens the ground under it). Its space is shared with `MatchGround`, which starts from it,
/// as the grid is too large to copy.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
#[component(immutable)]
pub struct MapBook {
    pub space: Arc<MapSpace>,
    pub bounds: Bounds,
    pub play: Bounds,
}

impl Default for MapBook {
    fn default() -> Self {
        Self {
            space: Arc::default(),
            bounds: Bounds::WORLD,
            play: Bounds::WORLD,
        }
    }
}

impl MapBook {
    /// The map's measure of distance.
    pub fn metric(&self) -> Metric {
        self.space.metric()
    }

    /// The place of the map's point `point`; an error unless it fits the map's metric and lies
    /// within its bounds.
    pub fn checked_position(&self, point: MapPoint) -> Result<Vec3, MapPointError> {
        point.place(self.metric(), self.bounds)
    }
}

impl MapBook {
    /// The map's space and bounds: on a planar map, its ground of its height grid, which the load
    /// gives when the map has one, as its `[ground]` reads it, flat with no grid; a spatial map's
    /// grid is its client's terrain alone. An error for a `[ground]` with no grid or on a spatial
    /// map, or coarse cells that do not fit the grid, or for a `[play]` area past the bounds.
    pub fn build(cx: &BookCx<'_>) -> Result<Self, BookError> {
        let sections = cx.source().map;
        let book = Self::of(sections, cx.given::<HeightGrid>());
        let at = BookPlace::MapSection(GroundData::KEY);
        let book = book.map_err(|problem| BookAt::mode(at).rule(problem))?;
        if !book.bounds.encloses(book.play) {
            let at = BookPlace::MapSection(PlayData::KEY);
            return Err(BookAt::mode(at).rule(PlayAreaError));
        }
        Ok(book)
    }

    /// The book of a map of `sections`, its bounds and its play area among them, and of its
    /// height grid `heights`, when it has one; an error as `build` gives for its ground.
    pub fn of(sections: &Sections, heights: Option<&HeightGrid>) -> Result<Self, GroundLoadError> {
        let bounds = sections.get::<BoundsData>();
        let bounds = bounds
            .expect("a map gives its bounds, as its read checks")
            .0;
        let play = sections.get::<PlayData>().map_or(bounds, |play| play.0);
        let metric = sections
            .get::<MetricData>()
            .map_or_else(Metric::default, |metric| metric.0);
        let data = sections.get::<GroundData>();
        let space = match (metric, heights, data) {
            (Metric::Spatial, _, Some(_)) => return Err(GroundLoadError::Spatial),
            (Metric::Spatial, _, None) => MapSpace::Spatial,
            (Metric::Planar, None, None) => MapSpace::default(),
            (Metric::Planar, None, Some(_)) => return Err(GroundLoadError::NoHeights),
            (Metric::Planar, Some(grid), data) => {
                let GroundData { split, high } = data.copied().unwrap_or_default();
                let ground = Ground::new(grid.clone(), split, high);
                MapSpace::Planar(ground.map_err(GroundLoadError::Ground)?)
            }
        };
        Ok(Self {
            space: Arc::new(space),
            bounds,
            play,
        })
    }
}

impl Book for MapBook {
    const SCRIPTS_ONLY: bool = false;
}

/// A map's `metric`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MetricData(pub Metric);

impl Section for MetricData {
    const TABLE: SectionTable = SectionTable::Map;
    const KEY: &'static str = "metric";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}

/// A map's `[bounds]`, which every map gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct BoundsData(pub Bounds);

impl Section for BoundsData {
    const TABLE: SectionTable = SectionTable::Map;
    const KEY: &'static str = "bounds";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}

/// A map's `[play]`, the area its players play in, within its bounds, which may reach past it as
/// Zero Hour's height map reaches its border past its active boundary; the bounds when a map gives
/// none (04-capabilities/airfields.md, A run enters at the play area's edge nearest its source).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PlayData(pub Bounds);

impl Section for PlayData {
    const TABLE: SectionTable = SectionTable::Map;
    const KEY: &'static str = "play";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}

#[cfg(test)]
mod tests {
    use campfire_math::Num;

    use super::*;
    use crate::map::ground::CellSplit;

    /// A spatial map holds no sim ground: its height grid is its client's terrain alone, and a
    /// `[ground]` of it is refused; a planar map of the same grid stands on it.
    #[test]
    fn a_spatial_map_holds_no_ground_and_refuses_a_ground_section() {
        let bounds = Bounds::new([Num::ZERO; 2], [Num::int(10); 2]).unwrap();
        let grid = HeightGrid::new([Num::ZERO; 2], Num::int(10), Num::ONE, 2, vec![4; 4]).unwrap();
        let sections = |metric, ground: Option<GroundData>| {
            let sections = Sections::default()
                .with(BoundsData(bounds))
                .with(MetricData(metric));
            match ground {
                Some(ground) => sections.with(ground),
                None => sections,
            }
        };
        let ground = GroundData::default();
        let spatial = MapBook::of(&sections(Metric::Spatial, None), Some(&grid)).unwrap();
        assert_eq!(*spatial.space, MapSpace::Spatial);
        // A map of no `[play]` plays in its bounds; one of a `[play]`, in it.
        assert_eq!(spatial.play, bounds);
        let play = Bounds::new([Num::ONE; 2], [Num::int(9); 2]).unwrap();
        let within = sections(Metric::Spatial, None).with(PlayData(play));
        assert_eq!(MapBook::of(&within, Some(&grid)).unwrap().play, play);
        assert_eq!(
            MapBook::of(&sections(Metric::Spatial, Some(ground)), Some(&grid)),
            Err(GroundLoadError::Spatial)
        );
        let planar = MapBook::of(&sections(Metric::Planar, Some(ground)), Some(&grid)).unwrap();
        let built = Ground::new(grid, CellSplit::default(), None).unwrap();
        assert_eq!(*planar.space, MapSpace::Planar(built));
        // The planar map's point stands 4 m up its ground; the spatial map's is its position.
        let position = Vec3::new(Num::int(5), Num::ONE, Num::int(5));
        assert_eq!(planar.space.point(position).y, Num::int(5));
        assert_eq!(spatial.space.point(position), position);
    }
}
