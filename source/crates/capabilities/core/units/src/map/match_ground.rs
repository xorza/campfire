use std::sync::Arc;

use bevy_ecs::change_detection::{DetectChanges, Ref};
use bevy_ecs::lifecycle::HookContext;
use bevy_ecs::query::Allow;
use bevy_ecs::resource::Resource;
use bevy_ecs::system::{Query, ResMut};
use bevy_ecs::world::{DeferredWorld, Mut, World};
use campfire_declarations::Cache;
use campfire_geometry::{Metric, Shape};
use campfire_math::{Num, Vec3};
use campfire_sim::{SimWorld, StableId, Unpredicted};

use crate::map::height_grid::HeightGrid;
use crate::map::lowered_samples::LoweredSamples;
use crate::map::map_book::MapBook;
use crate::map::map_space::MapSpace;

/// The match's ground as it stands, every read of the sim's ground among it: the map's, with the
/// samples the match lowered, as a building flattens the ground under it
/// (04-capabilities/00-overview.md, A building flattens the ground under it). Derived from the map
/// and the match's `LoweredSamples`, never state: it follows them as the tick begins, and at once
/// where the server lowers them.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct MatchGround {
    /// The map's space, its book's.
    map: Arc<MapSpace>,
    /// The map's space with the samples of `applied` lowered.
    space: MapSpace,
    applied: LoweredSamples,
}

impl Cache for MatchGround {
    fn installed(world: &World) -> Option<Self> {
        Some(Self::of(world.resource::<MapBook>()))
    }

    /// The map's ground, of no sample lowered.
    fn clear(&mut self) {
        self.space.clone_from(&self.map);
        self.applied = LoweredSamples::default();
    }
}

impl MatchGround {
    /// The ground of the map of `map`, of no sample lowered.
    pub fn of(map: &MapBook) -> Self {
        Self {
            map: Arc::clone(&map.space),
            space: MapSpace::clone(&map.space),
            applied: LoweredSamples::default(),
        }
    }

    /// The hook that builds it again from the map's book that replaces the book, as a test's load
    /// of a book does after the build installed it.
    pub(crate) fn map_replaced(mut world: DeferredWorld<'_>, context: HookContext) {
        if !world.contains_resource::<Self>() {
            return;
        }
        let map = world
            .get::<MapBook>(context.entity)
            .expect("the hook's entity holds the book it inserts");
        let ground = Self::of(map);
        *world.resource_mut::<Self>() = ground;
    }

    /// Follows the match's lowered samples, as the tick begins, where they changed: a client takes
    /// them as the server sends them, and a restore as its snapshot holds them.
    pub(crate) fn follow(
        mut ground: ResMut<'_, Self>,
        lowered: Query<'_, '_, Ref<'_, LoweredSamples>, Allow<Unpredicted>>,
    ) {
        if let Ok(lowered) = lowered.single()
            && lowered.is_changed()
        {
            ground.follow_to(&lowered);
        }
    }

    /// The map's ground with `lowered`'s samples, unless it holds them already: lowered in place
    /// where `lowered` lowers each sample it holds as far, as the match's list only lowers its
    /// samples, and from the map's where it does not, as a restore or a load in place.
    fn follow_to(&mut self, lowered: &LoweredSamples) {
        if self.applied == *lowered {
            return;
        }
        if !lowered.lowers_each_of(&self.applied) {
            self.space.clone_from(&self.map);
        }
        self.space.lower(lowered.as_slice());
        self.applied.clone_from(lowered);
    }

    /// Flattens the ground under a building of `shape` at `center`, as `Ground::flatten` gives
    /// it: the match's lowered samples take those it lowers, and the ground follows them at once,
    /// so what reads it later in the tick stands on it. Nothing on a flat ground or in 3D space.
    pub fn flatten(world: &mut World, center: Vec3, shape: Shape) {
        let mut flattened = Vec::new();
        if let MapSpace::Planar(ground) = &world.resource::<Self>().space {
            ground.flatten(center, shape, &mut flattened);
        }
        if flattened.is_empty() {
            return;
        }
        let entity = world
            .entity_of(StableId::MATCH)
            .expect("a match that places a building has its entity");
        let mut lowered = world
            .get_mut::<LoweredSamples>(entity)
            .expect("the match's entity holds its lowered samples");
        lowered.lower(&mut flattened);
        world.resource_scope(|world, mut ground: Mut<'_, Self>| {
            let lowered = world
                .get::<LoweredSamples>(entity)
                .expect("the match's entity holds its lowered samples");
            ground.follow_to(lowered);
        });
    }

    /// The height grid of the ground as it stands; none on a flat ground or in 3D space.
    pub const fn grid(&self) -> Option<&HeightGrid> {
        self.space.grid()
    }

    /// The map's measure of distance.
    pub const fn metric(&self) -> Metric {
        self.space.metric()
    }

    /// The point in space of the position `position`, as `MapSpace::point` gives it on this
    /// ground.
    pub fn point(&self, position: Vec3) -> Vec3 {
        self.space.point(position)
    }

    /// The position of the point in space `point`, as `MapSpace::position` gives it on this
    /// ground.
    pub fn position(&self, point: Vec3) -> Vec3 {
        self.space.position(point)
    }

    /// The highest of the coarse cells the line from `a` to `b` crosses, as
    /// `MapSpace::highest_along` finds it on this ground.
    pub fn highest_along(&self, a: Vec3, b: Vec3) -> Option<Num> {
        self.space.highest_along(a, b)
    }

    /// Whether the line in space from `from` to `to` clears this ground by `slack`, as
    /// `MapSpace::clear_line` tests it.
    pub fn clear_line(&self, from: Vec3, to: Vec3, slack: Num) -> bool {
        self.space.clear_line(from, to, slack)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::ground::{CellSplit, Ground};
    use crate::map::lowered_sample::LoweredSample;

    #[test]
    fn the_ground_is_the_maps_with_its_lowered_samples_and_clears_to_the_maps() {
        // The map: 2 × 2 samples 10 m apart at 4 m. Its far corner's sample lowered to 1 m, the
        // ground there is 1 m, and at the cell's middle, on the diagonal from 4 m to 1 m, 2.5 m.
        let grid = HeightGrid::new([Num::ZERO; 2], Num::int(10), Num::ONE, 2, vec![4; 4]).unwrap();
        let map = MapBook {
            space: Arc::new(MapSpace::Planar(
                Ground::new(grid, CellSplit::ZeroTwo, None).unwrap(),
            )),
            ..MapBook::default()
        };
        let mut ground = MatchGround::of(&map);
        let at = |x: i64| Vec3::new(Num::int(x), Num::ZERO, Num::int(x));
        let low = |index, height| LoweredSample { index, height };
        let of = |samples: &[LoweredSample]| {
            let mut lowered = LoweredSamples::default();
            lowered.lower(&mut samples.to_vec());
            lowered
        };
        // The ground of `lowered`'s samples followed from the map's at once.
        let once = |lowered: &LoweredSamples| {
            let mut ground = MatchGround::of(&map);
            ground.follow_to(lowered);
            ground
        };
        let lowered = of(&[low(3, 1)]);
        ground.follow_to(&lowered);
        assert_eq!(ground.point(at(10)).y, Num::ONE);
        assert_eq!(ground.point(at(5)).y, Num::HALF * 5);
        let samples =
            |ground: &MatchGround| ground.grid().map(HeightGrid::samples).unwrap().to_vec();
        assert_eq!(samples(&ground), [4, 4, 4, 1]);
        // The list lowered further, 0 to 2: the ground lowers it in place, as it stands followed
        // at once.
        let mut further = lowered.clone();
        further.lower(&mut [low(0, 2)]);
        ground.follow_to(&further);
        assert_eq!(samples(&ground), [2, 4, 4, 1]);
        assert_eq!(ground, once(&further));
        // A snapshot's list that drops 3 and holds 0 higher, at 3, gives the map's back where none
        // holds it and lowers the rest from the map's; one of none gives the map's.
        let restored = of(&[low(0, 3)]);
        ground.follow_to(&restored);
        assert_eq!(samples(&ground), [3, 4, 4, 4]);
        assert_eq!(ground, once(&restored));
        ground.follow_to(&LoweredSamples::default());
        assert_eq!(ground.point(at(10)).y, Num::int(4));
        ground.follow_to(&lowered);
        ground.clear();
        assert_eq!(ground, MatchGround::of(&map));
    }
}
