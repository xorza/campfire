use std::sync::Arc;

use bevy_ecs::resource::Resource;
use campfire_declarations::Book;
use campfire_values::{NameId, RegionId};

use crate::map::map_region::MapRegion;

/// The map's regions, by their place among its markers of a region: map data, not state, which the
/// mode, whose map holds the markers, builds.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
#[component(immutable)]
pub struct RegionBook(Arc<[MapRegion]>);

impl Book for RegionBook {
    const SCRIPTS_ONLY: bool = false;
}

impl RegionBook {
    /// The book of `regions`, in the order of their ids.
    pub fn new(regions: Vec<MapRegion>) -> Self {
        Self(regions.into())
    }

    /// The region `id`; none for one past the map's, as a client may send any.
    pub fn get(&self, id: RegionId) -> Option<&MapRegion> {
        self.0.get(id.index())
    }

    /// The regions the mode watches, in the order of their ids.
    pub fn watched(&self) -> impl Iterator<Item = (RegionId, &MapRegion)> {
        let regions = self.0.iter().enumerate();
        regions
            .filter(|(_, region)| region.is_watched())
            .map(|(at, region)| (RegionId::at(at), region))
    }
}
