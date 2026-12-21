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

    /// Lowers each of `samples`, which it sorts, a sample it already holds or `samples` holds twice
    /// to the lowest of its heights: the samples merge into the list from its end, each of them
    /// and each of the list moved once.
    pub(crate) fn lower(&mut self, samples: &mut [LoweredSample]) {
        samples.sort_unstable_by_key(|sample| sample.index);
        let held = &mut self.0;
        let (mut old, mut new) = (held.len(), samples.len());
        held.extend_from_slice(samples);
        // `held[..old]` and `samples[..new]` are still to merge, `held[at..]` merged: no fewer
        // slots lie between `old` and `at` than samples are left, so a write never reaches one
        // still to merge.
        let mut at = held.len();
        while new > 0 {
            let next = if old > 0 && held[old - 1].index >= samples[new - 1].index {
                old -= 1;
                held[old]
            } else {
                new -= 1;
                samples[new]
            };
            match held.get_mut(at) {
                Some(merged) if merged.index == next.index => {
                    merged.height = merged.height.min(next.height);
                }
                _ => {
                    at -= 1;
                    held[at] = next;
                }
            }
        }
        held.drain(old..at);
    }

    /// Whether it lowers each sample of `other` as far as `other` does, or further, as the list a
    /// match holds does each earlier one.
    pub(crate) fn lowers_each_of(&self, other: &Self) -> bool {
        let mut held = self.iter().peekable();
        other.iter().all(|sample| {
            while held.next_if(|own| own.index < sample.index).is_some() {}
            held.next_if(|own| own.index == sample.index)
                .is_some_and(|own| own.height <= sample.height)
        })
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
mod tests;
