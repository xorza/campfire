use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_geometry::Bounds;
use campfire_sim::{OnAny, SimComponent, SimWorld, StableId};
use campfire_states::{Replication, SentOnChange};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::map::map_book::MapBook;

/// The area the match plays in as it stands, within the map's bounds: the map's `[play]`, then the
/// one the mode last set (03-game-scripting.md, A mode moves the play area). State on the match's
/// entity.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PlayArea(Bounds);

impl PlayArea {
    /// The area a match of `map` starts with.
    pub const fn start(map: &MapBook) -> Self {
        Self(map.play)
    }

    pub const fn bounds(&self) -> Bounds {
        self.0
    }

    /// The area of the match of `world`.
    pub fn of_match(world: &World) -> Bounds {
        let entity = world.entity_of(StableId::MATCH);
        let held = entity.and_then(|entity| world.get::<Self>(entity));
        held.expect("the match's entity holds its play area").0
    }

    /// Plays the match of `world` in `area` from now on, which lies within the map's bounds.
    pub fn set(world: &mut World, area: Bounds) {
        debug_assert!(
            world.resource::<MapBook>().bounds.encloses(area),
            "the play area lies within the map's bounds"
        );
        let entity = world.entity_of(StableId::MATCH);
        let held = entity.and_then(|entity| world.get_mut::<Self>(entity));
        held.expect("the match's entity holds its play area")
            .set_if_neq(Self(area));
    }
}

impl SimComponent for PlayArea {
    const NAME: &'static str = "units.play_area";
    type Host = OnAny;

    // `players` declares its host, the match's entity.
    fn check(&self, world: &World, _: Entity) -> bool {
        world.resource::<MapBook>().bounds.encloses(self.0)
    }
}

impl Replication for PlayArea {
    const KIND: DataKind = DataKind::Match;
    type Sending = SentOnChange;
}

#[cfg(test)]
mod tests {
    use campfire_math::Num;

    use super::*;

    #[test]
    fn a_restored_play_area_lies_within_the_maps_bounds() {
        let square = |edge: i64| Bounds::new([Num::int(-edge); 2], [Num::int(edge); 2]).unwrap();
        let mut world = World::new();
        world.insert_resource(MapBook {
            bounds: square(10),
            play: square(5),
            ..MapBook::default()
        });
        let start = PlayArea::start(world.resource::<MapBook>());
        assert_eq!(start.bounds(), square(5));
        let checked =
            [5, 10, 11].map(|edge| PlayArea(square(edge)).check(&world, Entity::PLACEHOLDER));
        assert_eq!(checked, [true, true, false]);
    }
}
