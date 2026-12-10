use bevy_ecs::resource::Resource;
use bevy_ecs::world::World;
use campfire_declarations::Cache;
use campfire_geometry::GridOrder;

/// The order a search for a build's place visits its grid's points in, the match's own, made as
/// production installs, so no search orders them (04-capabilities/navigation.md, A search's order
/// has an owner).
#[derive(Resource, Debug)]
pub struct SearchOrder(GridOrder);

impl SearchOrder {
    pub const fn get(&self) -> &GridOrder {
        &self.0
    }
}

/// The install builds it, and no state changes it.
impl Cache for SearchOrder {
    fn installed(_: &World) -> Option<Self> {
        Some(Self(GridOrder::build()))
    }

    fn clear(&mut self) {}
}
