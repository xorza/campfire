use bevy_ecs::system::{Res, SystemParam};
use campfire_actions::ActionBook;
use campfire_common::PlayerSlot;
use campfire_declarations::ById;
use campfire_stats::{PlayerModifiers, TypeUpgrades};
use campfire_values::{ActionId, UnitType};

use crate::held_places::HeldPlaces;
use crate::holdings::{Holdings, Reserved};
use crate::limit_check::LimitCheck;
use crate::producer_spec::ProducerSpec;
use crate::queued_spec::QueuedSpec;
use crate::requirement_book::RequirementBook;
use crate::supply_book::SupplyBook;
use crate::supply_cost_book::SupplyCostBook;
use crate::train_queue::TrainQueue;

/// The books a train or a research is checked and paid by: the actions, each producer's data,
/// what each requires and makes, what a train costs in supply, the supply rules, none in a match
/// without supply, the unit types' upgrades, none in a match without stats, and the limits.
#[derive(SystemParam, Debug)]
pub(crate) struct ProductionBooks<'w, 's> {
    pub actions: Res<'w, ActionBook>,
    pub(crate) producers: Res<'w, ById<UnitType, ProducerSpec>>,
    pub(crate) requirements: Res<'w, RequirementBook>,
    pub(crate) queued: Res<'w, ById<ActionId, QueuedSpec>>,
    pub(crate) costs: Res<'w, SupplyCostBook>,
    pub(crate) rules: Res<'w, SupplyBook>,
    pub(crate) upgrades: Option<Res<'w, ById<UnitType, TypeUpgrades>>>,
    pub(crate) limits: LimitCheck<'w, 's>,
}

/// A train, as what its start checks beyond the core's checks of its slot reads it: its
/// producer's type and queue, the producer's owner and the modifiers the owner holds, and its
/// action.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TrainAsk<'a> {
    pub(crate) unit_type: UnitType,
    pub(crate) queue: &'a TrainQueue,
    pub(crate) owner: Option<PlayerSlot>,
    pub(crate) modifiers: Option<&'a PlayerModifiers>,
    pub(crate) action: ActionId,
    pub(crate) places: Option<&'a HeldPlaces>,
}

/// Whether a train passes what its start checks beyond the core's checks of its slot, and the
/// supply and the key of a limit it then holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TrainAdmission {
    Refused,
    /// It passes, of an owner whose supply does not count, of a unit of no limit.
    Free,
    /// It passes, and holds what it reserves of its owner's.
    Holds(Reserved),
}

impl ProductionBooks<'_, '_> {
    /// Whether the train or the research of `ask` passes what its start checks beyond the core's
    /// checks of its slot, by `holdings`: its queue has room, its owner meets its `requires`, a
    /// train at a place has a place its producer's units and queue leave free, its owner holds
    /// fewer units of its unit's limit than the most, and, for a train in a match with supply,
    /// has room under its cap for what it uses; a research uses none.
    pub(crate) fn admits(&self, holdings: &Holdings, ask: TrainAsk<'_>) -> TrainAdmission {
        let TrainAsk {
            unit_type,
            queue,
            owner,
            modifiers,
            action,
            places,
        } = ask;
        let capacity = self
            .producers
            .get(unit_type)
            .map(|production| production.queue);
        let room = capacity.is_some_and(|capacity| queue.has_room(capacity));
        if !room || !holdings.meet(owner, modifiers, self.requirements.of(action)) {
            return TrainAdmission::Refused;
        }
        let Some(made) = self.queued.get(action).and_then(|made| made.train()) else {
            return TrainAdmission::Free;
        };
        if places.is_some_and(|places| !places.admits(action, queue, &self.queued)) {
            return TrainAdmission::Refused;
        }
        if !self.limits.admits(holdings, owner, action) {
            return TrainAdmission::Refused;
        }
        let limit = self.limits.key(action);
        let cost = self.costs.cost(made.unit_type);
        let max = self.rules.0.map(|rules| u64::from(rules.max));
        match (max, owner) {
            (Some(max), Some(owner)) if holdings.has_room(owner, cost, max) => {
                TrainAdmission::Holds(Reserved {
                    owner,
                    supply: cost,
                    limit,
                })
            }
            (Some(_), _) => TrainAdmission::Refused,
            (None, Some(owner)) if limit.is_some() => TrainAdmission::Holds(Reserved {
                owner,
                supply: 0,
                limit,
            }),
            (None, _) => TrainAdmission::Free,
        }
    }
}
