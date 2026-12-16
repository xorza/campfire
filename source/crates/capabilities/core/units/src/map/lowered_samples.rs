use std::slice;

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_sim::{OnAny, SimComponent};
use campfire_states::{Replication, SentOnChange};
use campfire_visibility::DataKind;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use crate::map::height_grid::HeightGrid;
use crate::map::lowered_sample::LoweredSample;
use crate::map::map_book::MapBook;

/// The samples of the map's height grid that the match lowered, as a building flattens the ground
/// under it (04-capabilities/00-overview.md, A building flattens the ground under it): state on the
/// match's entity, each sample once, by its index in the grid, row after row, at a height below the
/// map's; none on a map of no grid.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct LoweredSamples(Vec<LoweredSample>);

impl LoweredSamples {
    /// Each lowered sample, by index.
    pub fn iter(&self) -> slice::Iter<'_, LoweredSample> {
        self.0.iter()
    }

    /// Each lowered sample, by index.
    pub const fn as_slice(&self) -> &[LoweredSample] {
        self.0.as_slice()
    }

    /// Lowers each of `samples`, a sample it already holds to the lower of its two heights.
    pub(crate) fn lower(&mut self, samples: impl IntoIterator<Item = LoweredSample>) {
        self.0.extend(samples);
        self.0
            .sort_unstable_by_key(|sample| (sample.index, sample.height));
        self.0.dedup_by_key(|sample| sample.index);
    }
}

impl<'a> IntoIterator for &'a LoweredSamples {
    type Item = &'a LoweredSample;
    type IntoIter = slice::Iter<'a, LoweredSample>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// A snapshot is untrusted, so samples out of order or held twice fail to decode.
impl<'de> Deserialize<'de> for LoweredSamples {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let samples = Vec::<LoweredSample>::deserialize(deserializer)?;
        if !samples.is_sorted_by(|a, b| a.index < b.index) {
            return Err(D::Error::custom(
                "lowered samples out of order or held twice",
            ));
        }
        Ok(Self(samples))
    }
}

impl SimComponent for LoweredSamples {
    const NAME: &'static str = "units.lowered_samples";
    type Host = OnAny;

    // `players` declares its host, the match's entity; each sample lies on the map's grid, below
    // the map's height there.
    fn check(&self, world: &World, _: Entity) -> bool {
        let map = world.resource::<MapBook>();
        let samples = map.space.grid().map_or(&[][..], HeightGrid::samples);
        self.iter().all(|lowered| {
            usize::try_from(lowered.index)
                .ok()
                .and_then(|index| samples.get(index))
                .is_some_and(|&map| lowered.height < map)
        })
    }
}

impl Replication for LoweredSamples {
    const KIND: DataKind = DataKind::Match;
    type Sending = SentOnChange;
}

#[cfg(test)]
mod tests {
    use campfire_codec::Binary;
    use campfire_math::Num;

    use super::*;
    use crate::map::ground::{CellSplit, Ground};
    use crate::map::map_space::MapSpace;

    #[test]
    fn samples_lower_to_the_lowest_each_once_in_order_and_decode_only_so() {
        let low = |index, height| LoweredSample { index, height };
        let mut lowered = LoweredSamples::default();
        lowered.lower([low(5, 3), low(2, 4)]);
        lowered.lower([low(5, 1), low(7, 2), low(2, 6)]);
        let held = lowered.iter().copied().collect::<Vec<_>>();
        assert_eq!(held, [low(2, 4), low(5, 1), low(7, 2)]);
        assert_eq!(
            Binary::decode::<LoweredSamples>(&Binary::encode(&lowered)).ok(),
            Some(lowered)
        );
        // A snapshot of samples out of order, or of one twice, fails to decode.
        for samples in [vec![low(5, 1), low(2, 4)], vec![low(2, 4), low(2, 1)]] {
            let bytes = Binary::encode(&samples);
            assert!(Binary::decode::<LoweredSamples>(&bytes).is_err());
        }
        // A restore holds samples of the map's grid, 3 × 3 here, each below the map's 4 there:
        // the sample 8 at 3 passes, 9 is past the grid, 8 at 4 is no lower, and a map of no grid
        // holds none.
        let grid = HeightGrid::new([Num::ZERO; 2], Num::ONE, Num::ONE, 3, vec![4; 9]).unwrap();
        let ground = Ground::new(grid, CellSplit::ZeroTwo, None).unwrap();
        let mut world = World::new();
        world.insert_resource(MapBook {
            space: MapSpace::Planar(ground),
            ..MapBook::default()
        });
        let of = |samples: &[LoweredSample]| {
            let mut lowered = LoweredSamples::default();
            lowered.lower(samples.iter().copied());
            lowered
        };
        let checked = [low(8, 3), low(9, 3), low(8, 4)]
            .map(|sample| of(&[sample]).check(&world, Entity::PLACEHOLDER));
        assert_eq!(checked, [true, false, false]);
        world.insert_resource(MapBook::default());
        assert!(!of(&[low(0, 0)]).check(&world, Entity::PLACEHOLDER));
        assert!(of(&[]).check(&world, Entity::PLACEHOLDER));
    }
}
