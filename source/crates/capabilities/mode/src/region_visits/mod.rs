use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::query::{Allow, With, Without};
use bevy_ecs::resource::Resource;
use bevy_ecs::system::{Local, Query, Res, ResMut};
use bevy_ecs::world::World;
use campfire_sim::{EntityIndex, Position, SimResource, StableId};
use campfire_units::{BodyUnit, Dead, MapRegion, RegionBook};
use campfire_values::RegionId;
use serde::{Deserialize, Serialize};

/// Who stands in each region the mode watches, as the last tick's hooks found them, and who came into it
/// and who left it since the tick before, each by region, then stable id
/// (04-capabilities/games.md, A watched region knows who came and who left).
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionVisits {
    inside: Vec<Visit>,
    entered: Vec<Visit>,
    left: Vec<Visit>,
}

/// A unit of a region: in it, come into it or gone from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) struct Visit {
    pub(crate) region: RegionId,
    pub(crate) unit: StableId,
}

/// The living units of a body, those inside a container too.
type LivingUnits = (With<BodyUnit>, Without<Dead>, Allow<Disabled>);

impl RegionVisits {
    /// Finds the living units that stand in each watched region, inside or on its edge, a rider
    /// where its container stands; one that did not at the tick before came into it, and one that
    /// did, and lives and does no more, left it.
    pub(crate) fn follow(
        mut visits: ResMut<'_, Self>,
        (regions, index): (Res<'_, RegionBook>, Res<'_, EntityIndex>),
        units: Query<'_, '_, (&'static StableId, &'static Position), LivingUnits>,
        mut inside: Local<'_, Vec<Visit>>,
    ) {
        inside.clear();
        for (region, area) in regions.watched() {
            let held = units.iter().filter(|(_, at)| area.contains(at.get()));
            inside.extend(held.map(|(&unit, _)| Visit { region, unit }));
        }
        inside.sort_unstable();
        if visits.entered.is_empty() && visits.left.is_empty() && visits.inside == *inside {
            return;
        }
        let visits = &mut *visits;
        let stands = |unit| index.get(unit).is_some_and(|at| units.contains(at));
        let of = |from: &[Visit], visit: &Visit| from.binary_search(visit).is_ok();
        visits.entered.clear();
        let came = inside.iter().filter(|visit| !of(&visits.inside, visit));
        visits.entered.extend(came);
        visits.left.clear();
        let gone = visits.inside.iter().filter(|visit| !of(&inside, visit));
        visits.left.extend(gone.filter(|visit| stands(visit.unit)));
        visits.inside.clone_from(&inside);
    }

    /// The units that stand in `region`, in order of stable id.
    pub(crate) fn inside(&self, region: RegionId) -> impl Iterator<Item = StableId> + '_ {
        let from = self.inside.partition_point(|visit| visit.region < region);
        let to = self.inside.partition_point(|visit| visit.region <= region);
        self.inside[from..to].iter().map(|visit| visit.unit)
    }

    /// Whether `visit`'s unit came into its region since the tick before.
    pub(crate) fn has_entered(&self, visit: Visit) -> bool {
        self.entered.binary_search(&visit).is_ok()
    }

    /// Whether `visit`'s unit left its region since the tick before.
    pub(crate) fn has_left(&self, visit: Visit) -> bool {
        self.left.binary_search(&visit).is_ok()
    }
}

impl SimResource for RegionVisits {
    const NAME: &'static str = "mode.region_visits";

    // Each list is in order, each visit once, as its searches need, and of a region the mode
    // watches, and who came in is in.
    fn check(&self, world: &World) -> bool {
        let regions = world.resource::<RegionBook>();
        let watched =
            |visit: &Visit| (regions.get(visit.region)).is_some_and(MapRegion::is_watched);
        let lists = [&self.inside, &self.entered, &self.left];
        let ordered = lists.iter().all(|list| list.is_sorted_by(|a, b| a < b));
        ordered
            && lists.into_iter().flatten().all(watched)
            && (self.entered.iter()).all(|visit| self.inside.binary_search(visit).is_ok())
    }
}

#[cfg(test)]
mod tests;
