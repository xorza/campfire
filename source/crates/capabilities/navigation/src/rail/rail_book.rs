use bevy_ecs::resource::Resource;
use campfire_declarations::{Book, BookAt, BookCx, BookError, BookPlace, Sections};
use campfire_units::{MapBook, MapPoint};

use crate::error::NavigationDataError;
use crate::rail::map_rails_data::MapRailsData;
use crate::rail::rail_line::{RailLine, RailLineOf};

/// The map's rail lines, by their places in its list. Map data, not state: a restore takes it
/// from the map, as a new match does.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
#[component(immutable)]
pub struct RailBook(Vec<RailLine>);

impl RailBook {
    /// The map's rail lines; an error for a point that has no place on the map, or a line of no
    /// shape of one.
    pub(crate) fn build(cx: &BookCx<'_>) -> Result<Self, BookError> {
        let map = cx.book::<MapBook>()?;
        let book = Self::of(map, cx.source().map);
        book.map_err(|problem| BookAt::mode(BookPlace::Map).rule(problem))
    }

    /// The book of a map of `sections`, as `map` places its points; an error as `build` gives.
    fn of(map: &MapBook, sections: &Sections) -> Result<Self, NavigationDataError> {
        let position = |point: &MapPoint| {
            map.checked_position(*point)
                .map_err(NavigationDataError::Point)
        };
        let rails = sections.get::<MapRailsData>().into_iter();
        let mut lines = Vec::new();
        for (at, rail) in rails.flat_map(|rails| &rails.0).enumerate() {
            let points = rail.points.iter().map(position);
            let line = RailLine::new(RailLineOf {
                points: points.collect::<Result<_, _>>()?,
                closed: rail.closed,
                stops: &rail.stops,
                covered: &rail.covered,
            });
            lines.push(line.ok_or(NavigationDataError::RailLine(at))?);
        }
        Ok(Self(lines))
    }

    /// The line at `rail` of the map's; none past the last.
    pub fn line(&self, rail: u32) -> Option<&RailLine> {
        self.0.get(usize::try_from(rail).ok()?)
    }
}

impl Book for RailBook {
    const SCRIPTS_ONLY: bool = false;
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use campfire_declarations::Sections;
    use campfire_units::MapBook;

    use crate::rail::map_rails_data::{MapRailsData, RailLineData};
    use crate::rail::rail_book::RailBook;

    impl RailBook {
        /// The rail lines `rails` of the map `map`.
        pub fn of_lines(map: &MapBook, rails: Vec<RailLineData>) -> Self {
            let sections = Sections::default().with(MapRailsData(rails));
            Self::of(map, &sections).expect("a test's rails hold")
        }
    }
}
