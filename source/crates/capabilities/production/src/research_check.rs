use std::iter;

use bevy_ecs::entity::Entity;
use bevy_ecs::query::QueryFilter;
use bevy_ecs::system::Query;
use campfire_declarations::ById;
use campfire_players::PlayerRows;
use campfire_sim::StableId;
use campfire_stats::{Modifiers, PlayerModifiers, TypeUpgrades};
use campfire_units::Owner;
use campfire_values::{ActionId, UnitType};

use crate::queued_spec::QueuedSpec;
use crate::research_data::ResearchHolder;
use crate::research_spec::ResearchSpec;
use crate::train_queue::TrainQueue;

/// What a research's check of what is held or queued reads of each unit with a queue, dead or
/// living, in the world or riding: its id, its owner, its queue, and the modifiers it carries. A
/// query of these allows `Disabled`, or a research a rider's queue holds would be queued, and
/// paid, a second time (04-capabilities/production.md, A rider counts for its player).
pub(crate) type Queues = (
    &'static StableId,
    &'static UnitType,
    Option<&'static Owner>,
    &'static TrainQueue,
    Option<&'static Modifiers>,
);

/// What a research's refusal reads: the players' modifiers, what each queued action makes, the
/// unit types' upgrades, none in a match without stats, and the producers' queues.
#[derive(Debug)]
pub(crate) struct ResearchCheck<'a, 'w, 's, F: QueryFilter> {
    pub(crate) players: &'a PlayerRows<'w, 's, PlayerModifiers>,
    pub(crate) queued: &'a ById<ActionId, QueuedSpec>,
    pub(crate) upgrades: Option<&'a ById<UnitType, TypeUpgrades>>,
    pub(crate) queues: &'a Query<'w, 's, Queues, F>,
}

impl<F: QueryFilter> ResearchCheck<'_, '_, '_, F> {
    /// Whether the research `spec`, ordered of the unit `id` of `entity`, is refused: its modifier,
    /// or one its modifier withholds by its producer's type's upgrades, is held or queued already,
    /// a player research's by its producer's player or in the queue of any unit of that player, a
    /// producer research's by its producer, from itself, or in its own queue
    /// (04-capabilities/production.md, An upgrade is a modifier); or a modifier that withholds an
    /// upgrade its modifier triggers is held by the player or the producer, or queued as a player
    /// research by the player's units or as any research by the producer, as the upgrade's own test
    /// reads the player's and the unit's modifiers alike, so no research pays for an upgrade its
    /// conflict then withholds (04-capabilities/production.md, A conflict holds back both of its
    /// sides). A player research of a producer of no player counts as held, as no player could hold
    /// it.
    pub(crate) fn refuses(&self, spec: ResearchSpec, id: StableId, entity: Entity) -> bool {
        let (_, &unit_type, owner, queue, carried) =
            self.queues.get(entity).expect("a producer has a queue");
        if spec.holder == ResearchHolder::Player && owner.is_none() {
            return true;
        }
        let upgrades = self.upgrades.and_then(|upgrades| upgrades.get(unit_type));
        let player = self.players.of(owner);
        let player_holds = |modifier| player.is_some_and(|held| held.holds(modifier));
        let own_holds =
            |modifier| carried.is_some_and(|carried| carried.get(modifier, Some(id)).is_some());
        // Whether `queue` holds a research of `modifier`, of `holder` or of either.
        let queued = |queue: &TrainQueue, holder: Option<ResearchHolder>, modifier| {
            queue.entries().iter().any(|entry| {
                let research = self
                    .queued
                    .get(entry.action)
                    .and_then(|made| made.research());
                research.is_some_and(|research| {
                    research.modifier == modifier
                        && holder.is_none_or(|holder| research.holder == holder)
                })
            })
        };
        let player_queued = |holder: Option<ResearchHolder>, modifier| {
            owner.is_some_and(|owner| {
                self.queues.iter().any(|(_, _, unit_owner, queue, _)| {
                    unit_owner
                        .is_some_and(|unit_owner| unit_owner.player_slot() == owner.player_slot())
                        && queued(queue, holder, modifier)
                })
            })
        };
        let withheld = upgrades
            .into_iter()
            .flat_map(|upgrades| upgrades.withheld(spec.modifier));
        let mut own = iter::once(spec.modifier).chain(withheld);
        let held = own.any(|modifier| match spec.holder {
            ResearchHolder::Producer => {
                own_holds(modifier) || queued(queue, Some(spec.holder), modifier)
            }
            ResearchHolder::Player => {
                player_holds(modifier) || player_queued(Some(spec.holder), modifier)
            }
        });
        let mut withholding = upgrades
            .into_iter()
            .flat_map(|upgrades| upgrades.withholding(spec.modifier));
        held || withholding.any(|conflict| {
            player_holds(conflict)
                || own_holds(conflict)
                || queued(queue, None, conflict)
                || player_queued(Some(ResearchHolder::Player), conflict)
        })
    }
}
