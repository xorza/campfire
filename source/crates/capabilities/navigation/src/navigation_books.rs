use std::sync::Arc;

use campfire_common::DeclaredName;
use campfire_declarations::{
    BookAt, BookCx, BookError, BookPlace, NamesListError, Section, Sections,
};
use campfire_geometry::Polygon;
use campfire_math::Num;
use campfire_units::{DeclaredTags, Layer, MapBook, MapPoint, Surface, Wall, WallBook};
use campfire_values::{NameId, Names, NamesError};

use crate::Navigation;
use crate::error::NavigationDataError;
use crate::map_navigation_data::MapNavigationData;
use crate::mode_navigation_data::ModeNavigationData;

impl Navigation {
    /// The rule of a mode that declares navigation: its map has a pathing grid.
    pub(crate) fn pathing_rule(cx: &BookCx<'_>) -> Result<(), BookError> {
        if cx.map_section::<MapNavigationData>().is_none() {
            let at = BookPlace::MapSection(MapNavigationData::KEY);
            let problem = NavigationDataError::NoPathingGrid;
            return Err(BookAt::mode(at).rule(problem));
        }
        Ok(())
    }

    /// Adds the names of the mode's layers, each a tag.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "a book's builder and an extension take the build's signature"
    )]
    pub(crate) fn layer_tags(cx: &BookCx<'_>, tags: &mut DeclaredTags) -> Result<(), BookError> {
        let data = cx.mode_section::<ModeNavigationData>().into_iter();
        tags.extend(data.flat_map(|data| &data.layers));
        Ok(())
    }

    /// The names of the mode's layers; an error for a name twice, or past the most layers a match
    /// holds.
    pub(crate) fn layer_names(cx: &BookCx<'_>) -> Result<Arc<Names<Layer>>, BookError> {
        let data = cx.mode_section::<ModeNavigationData>();
        Self::names_of(data.into_iter().flat_map(|data| &data.layers))
    }

    /// The names of the mode's surfaces; an error for a name twice, or past the most surfaces a
    /// mode declares (04-capabilities/navigation.md, A walker moves on its surfaces).
    pub(crate) fn surface_names(cx: &BookCx<'_>) -> Result<Arc<Names<Surface>>, BookError> {
        let data = cx.mode_section::<ModeNavigationData>();
        Self::names_of(data.into_iter().flat_map(|data| &data.surfaces))
    }

    /// The names of a list of the mode's `[navigation]`; an error as `layer_names` gives.
    fn names_of<'a, T: NameId<Scope = ()>>(
        list: impl Iterator<Item = &'a DeclaredName>,
    ) -> Result<Arc<Names<T>>, BookError> {
        let mut names = Names::default();
        for name in list {
            names.try_add(name.as_str()).map_err(|error| {
                let error = match error {
                    NamesError::Full => NamesListError::TooMany,
                    NamesError::Repeated => NamesListError::Repeated(name.clone()),
                };
                let at = BookPlace::Section(ModeNavigationData::KEY);
                BookAt::mode(at).rule(error)
            })?;
        }
        Ok(Arc::new(names))
    }

    /// The map's walls, each on the layer it names, of the surface it names, which the map's
    /// `[navigation]` holds; an error for a wall on a layer or of a surface the mode does not
    /// declare, points that make no simple polygon, or a point that has no place on the map.
    pub fn walls(cx: &BookCx<'_>) -> Result<WallBook, BookError> {
        let map = cx.book::<MapBook>()?;
        let names = WallNames {
            layers: cx.names_if::<Layer>()?.map(|layers| &**layers),
            surfaces: cx.names_if::<Surface>()?.map(|surfaces| &**surfaces),
        };
        let walls = Self::walls_of(map, cx.source().map, names);
        walls.map_err(|problem| BookAt::mode(BookPlace::Map).rule(problem))
    }

    /// The walls of a map of `sections`, as `map` places their points, on the layers and of the
    /// surfaces `names` names, none but the first layer and no surface without them; an error as
    /// `walls` gives.
    pub fn walls_of(
        map: &MapBook,
        sections: &Sections,
        names: WallNames<'_>,
    ) -> Result<WallBook, NavigationDataError> {
        let position = |point: &MapPoint| {
            map.checked_position(*point)
                .map_err(NavigationDataError::Point)
        };
        let data = sections
            .get::<MapNavigationData>()
            .into_iter()
            .flat_map(|navigation| &navigation.walls);
        let mut walls = Vec::new();
        for (wall, data) in data.enumerate() {
            let layer = match &data.layer {
                Some(name) => {
                    let named = names.layers.and_then(|layers| layers.named(name.as_str()));
                    named.ok_or_else(|| NavigationDataError::UnknownLayer(name.clone()))?
                }
                None => Layer::FIRST,
            };
            let surface = data.surface.as_ref().map(|name| {
                let named = names
                    .surfaces
                    .and_then(|surfaces| surfaces.named(name.as_str()));
                named.ok_or_else(|| NavigationDataError::UnknownSurface(name.clone()))
            });
            let plane = data.points.iter().map(|point| {
                let at = position(point)?;
                Ok([at.x, at.z])
            });
            let plane = plane.collect::<Result<Vec<[Num; 2]>, NavigationDataError>>()?;
            let area = Polygon::new(plane)
                .map_err(|problem| NavigationDataError::Wall { wall, problem })?;
            walls.push(Wall {
                layer,
                surface: surface.transpose()?,
                area,
            });
        }
        Ok(WallBook::new(&walls))
    }
}

/// The names a map's walls take: the mode's layers and its surfaces, none of a mode that names
/// none.
#[derive(Debug, Clone, Copy, Default)]
pub struct WallNames<'a> {
    pub layers: Option<&'a Names<Layer>>,
    pub surfaces: Option<&'a Names<Surface>>,
}
