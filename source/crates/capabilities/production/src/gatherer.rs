use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_actions::ActionKind;
use campfire_common::Tick;
use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, PerId};
use campfire_math::Vec3;
use campfire_players::PlayersWorld;
use campfire_sim::{
    DueIndex, SimComponent, StableId, TimedKept, TimedProcess, TimedRuns, UnitDues,
};
use campfire_states::{Replication, SentPredicted};
use campfire_units::UnitEntity;
use campfire_values::{NameId, ResourceId, UnitType};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::Production;
use crate::order_dues::{self, StandingOrder};

/// A unit that gathers, as one whose slots hold a gather: its gather loop, none while it has
/// none, the load it carries, which it keeps when its loop ends, and the node it gathered last,
/// which it goes back to after a return of its load. Its hook pushes its unit into the index of
/// the gatherers at each insert, a spawn's and a restore's alike.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[component(on_insert = DueIndex::<Self>::pushed)]
pub struct Gatherer {
    order: Option<GatherOrder>,
    load: Option<Load>,
    last: Option<NodeAt>,
}

/// A gather loop: the gather in `slot`, its node, and its step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GatherOrder {
    pub slot: u8,
    pub node: NodeAt,
    pub step: GatherStep,
}

/// A node, and where it stood as the loop chose it, for the search of another near it once it is
/// gone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeAt {
    pub node: StableId,
    pub position: Vec3,
}

/// Where a worker is in its loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GatherStep {
    /// Its order applied this tick, aimed at its node, and waits for its check.
    Ordered,
    /// It walks to its node.
    ToNode,
    /// It waits at its node, which another holds, from the tick `since`.
    Waiting { since: Tick },
    /// It holds its node and gathers, from the tick `since`.
    Gathering { since: Tick },
    /// It takes its load to the drop-off it chose, none until it chooses one.
    ToDropOff { drop_off: Option<StableId> },
    /// It stands at the drop-off it reached, from the tick `since`, until its load joins its
    /// player's.
    Delivering { drop_off: StableId, since: Tick },
    /// It enters `dock`, its node or the drop-off it chose, from the start of the dock's drive to
    /// its point (04-capabilities/production.md, A dock may drive its gatherer through).
    Entering { dock: StableId },
    /// It leaves `dock` by the end of its drive, then goes on as `then` says.
    Exiting { dock: StableId, then: ExitTo },
    /// It found nowhere to go, and walks to the unit of its player it regroups at, none until it
    /// chooses one, and stands there, until a search finds a node or a drop-off for its load
    /// (04-capabilities/production.md, A gatherer with nowhere to go regroups).
    Regrouping { at: Option<StableId> },
}

impl GatherStep {
    /// Whether a worker at this step may hold its node: as it gathers, as it goes to take the node
    /// that freed to it as it waited (04-capabilities/production.md, A node's workers wait at its
    /// places), and as it drives through a dock (04-capabilities/production.md, A dock may drive
    /// its gatherer through).
    pub(crate) const fn holds(self) -> bool {
        matches!(
            self,
            Self::ToNode | Self::Gathering { .. } | Self::Entering { .. } | Self::Exiting { .. }
        )
    }
}

/// Where a worker goes once it leaves a dock by its drive: to a drop-off with its load, to its
/// node, to regroup, or nowhere, as its loop ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExitTo {
    DropOff,
    Node,
    Regroup,
    End,
}

/// What a worker carries: an amount of one player resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Load {
    pub resource: ResourceId,
    pub amount: u32,
}

impl Gatherer {
    pub const fn order(self) -> Option<GatherOrder> {
        self.order
    }

    pub const fn load(self) -> Option<Load> {
        self.load
    }

    pub const fn last(self) -> Option<NodeAt> {
        self.last
    }

    /// Sets its loop, its unit due at once in `dues` with one. A checked loop's node becomes the
    /// last it chose; an order not checked yet names a unit that may be no node, such as a
    /// drop-off, so the last stays.
    pub(crate) fn set(&mut self, order: Option<GatherOrder>, dues: &mut UnitDues<'_, Self>) {
        if let Some(order) = order
            && !matches!(order.step, GatherStep::Ordered)
        {
            self.last = Some(order.node);
        }
        self.order = order;
        dues.push(Self::due(&(), self));
    }

    /// Sets the loop of the gatherer of `entity` in `world`, as an exclusive system does.
    pub(crate) fn set_in(world: &mut World, entity: Entity, order: Option<GatherOrder>) {
        order_dues::change(world, entity, |gatherer: &mut Self, dues| {
            gatherer.set(order, dues);
        });
    }

    pub const fn carry(&mut self, load: Option<Load>) {
        self.load = load;
    }
}

impl StandingOrder for Gatherer {
    fn has_order(&self) -> bool {
        self.order.is_some()
    }
}

/// A gatherer is due at once while it has a loop, as each step of a loop runs in each tick
/// (04-capabilities/00-overview.md, One due index for each timed process).
impl TimedProcess for Gatherer {
    const RUNS: TimedRuns = TimedRuns::EveryRole;
    const KEPT: TimedKept = TimedKept::BySetters;
    type Parts = &'static Self;
    type Books = ();

    fn due((): &(), gatherer: &Self) -> Option<Tick> {
        gatherer.order.map(|_| Tick::ZERO)
    }
}

impl SimComponent for Gatherer {
    const NAME: &'static str = "production.gatherer";
    type Host = UnitEntity;

    // A load of a resource the mode lacks would join no amount, and one with no last node has no
    // node to go back to; a checked loop's node is the last it chose. A step's tick of any value
    // is compared, not counted from; a node lies within the world's bound, as every place does.
    fn check(&self, world: &World, _: Entity) -> bool {
        let resources = world.declared_resources();
        let load = self
            .load
            .is_none_or(|load| load.resource.index() < resources && self.last.is_some());
        let order = self
            .order
            .is_none_or(|order| order.step == GatherStep::Ordered || self.last == Some(order.node));
        let node = |node: NodeAt| node.position.within_bound();
        let places = self.last.is_none_or(node) && self.order.is_none_or(|order| node(order.node));
        load && order && places
    }
}

impl Replication for Gatherer {
    const KIND: DataKind = DataKind::Prediction;
    type Sending = SentPredicted;
}

impl PerId<UnitType> for Gatherer {
    const SCRIPTS_ONLY: bool = false;
}

impl Gatherer {
    /// A gatherer of each unit type that stands and places a gather in its slots.
    pub fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            if Production::slots(cx, unit, ActionKind::Gather) {
                book.set(unit.unit_type, Self::default());
            }
        }
        Ok(book.build())
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use campfire_sim::UnitDues;

    use crate::gatherer::{GatherOrder, Gatherer, Load, NodeAt};

    impl Gatherer {
        /// Sets its loop as `set` does, with no index: for a gatherer a test or a bench makes,
        /// whose insert then pushes its unit, and for a loop a test ends, which pushes nothing.
        pub fn set_unindexed(&mut self, order: Option<GatherOrder>) {
            self.set(order, &mut UnitDues::loose());
        }

        /// A gatherer of `order`, `load` and `last` as given, whether they keep the rules `set`
        /// keeps or not, as a restore may read one.
        pub const fn of_fields(
            order: Option<GatherOrder>,
            load: Option<Load>,
            last: Option<NodeAt>,
        ) -> Self {
            Self { order, load, last }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use campfire_math::Num;
    use campfire_names::MatchNames;
    use campfire_sim::IdAllocator;
    use campfire_values::Names;

    use super::*;

    #[test]
    fn a_restored_gatherer_carries_a_known_resource_with_a_node_to_go_back_to() {
        // A match of gold alone: wood, the second of two resources, is not its own.
        let mut world = World::new();
        let mut names = MatchNames::default();
        names.set_table(Arc::new(Names::<ResourceId>::unique(["gold"])));
        world.insert_resource(names);
        let entity = world.spawn_empty().id();
        let [gold, wood] = [0, 1].map(ResourceId::new);
        let mut ids = IdAllocator::default();
        let [first, second] = [0, 1].map(|z| NodeAt {
            node: ids.allocate(),
            position: Vec3::new(Num::ZERO, Num::ZERO, Num::int(z)),
        });
        let load = |resource| Load {
            resource,
            amount: 5,
        };
        let order = |node| GatherOrder {
            slot: 0,
            node,
            step: GatherStep::ToNode,
        };
        let checks =
            |order, load, last| Gatherer::of_fields(order, load, last).check(&world, entity);
        assert!(checks(None, None, None));
        assert!(checks(None, Some(load(gold)), Some(first)));
        assert!(checks(Some(order(first)), None, Some(first)));
        assert!(!checks(None, Some(load(wood)), Some(first)));
        assert!(!checks(None, Some(load(gold)), None));
        assert!(!checks(Some(order(first)), None, Some(second)));
        assert!(!checks(Some(order(first)), None, None));
        // An order not checked yet names any unit, and keeps the last node it chose.
        let ordered = GatherOrder {
            step: GatherStep::Ordered,
            ..order(second)
        };
        assert!(checks(Some(ordered), Some(load(gold)), Some(first)));
        let mut gatherer = Gatherer::default();
        gatherer.set_unindexed(Some(order(first)));
        gatherer.set_unindexed(Some(ordered));
        assert_eq!(gatherer.last(), Some(first));
        gatherer.set_unindexed(Some(order(second)));
        assert_eq!(gatherer.last(), Some(second));
    }
}
