use std::ops::ControlFlow;

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::{With, Without};
use bevy_ecs::system::{Local, Query, Res, SystemState};
use bevy_ecs::world::World;
use campfire_actions::{ActionBook, ActionKind, ActionTarget, Aim, Targets, UnslottedCast};
use campfire_declarations::ById;
use campfire_geometry::Placed;
use campfire_script::{ActionCast, ScriptsWorld};
use campfire_sim::{Position, SimComponent, SimTick, StableId};
use campfire_states::{Replication, SentPredicted};
use campfire_units::{Body, Dead, Layer, Owner, UnitEntity, UnitsNear, UnitsWorld};
use campfire_values::{ActionId, Allegiance, PackageIndex, Rank, TagSet, Team, UnitTags, UnitType};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::pickup_spec::PickupSpec;

/// Marks a unit of a type of `pickup`, which the first unit that touches it takes
/// (04-capabilities/interaction.md, A pickup goes to the first unit that touches it).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pickup;

/// What the pass reads to find the tick's takes: the pickups, the units that may take one, which
/// hold a body and a player, the targets, the grid of the bodies, and the books of the pickups
/// and their actions.
type Touch = (
    Query<
        'static,
        'static,
        (
            Entity,
            &'static StableId,
            &'static Position,
            &'static Team,
            &'static UnitType,
            Option<&'static Body>,
            Option<&'static UnitTags>,
        ),
        (With<Pickup>, Without<Dead>),
    >,
    Query<
        'static,
        'static,
        (&'static Body, &'static Owner, Option<&'static UnitTags>),
        Without<Pickup>,
    >,
    Targets<'static, 'static>,
    UnitsNear<'static>,
    Res<'static, ById<UnitType, PickupSpec>>,
    Res<'static, ActionBook>,
);

/// A take the tick found: the pickup, of `entity`, the unit that takes it, for its allegiance,
/// and the pickup's action, of `package`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Take {
    pickup: StableId,
    entity: Entity,
    taker: StableId,
    allegiance: Allegiance,
    action: ActionId,
    package: PackageIndex,
}

impl Pickup {
    /// Gives each pickup to the first unit that touches it, after the units moved: of the living
    /// units of a player on its layer, its body's or the first, whose bodies come within its
    /// radius of its center, whose tags block no use, that its takers select by how the pickup's
    /// team regards theirs and their tags, whose tags its action's `when` passes, and that the
    /// action's filter lets aim at it, the lowest stable id. Each take, by the pickup's stable id,
    /// runs the action in one call, the taker acting and the pickup reached, and then the pickups
    /// taken go, whether their call failed or not.
    pub(crate) fn take(
        world: &mut World,
        touch: &mut SystemState<Touch>,
        (mut takes, mut gone): (Local<'_, Vec<Take>>, Local<'_, Vec<Entity>>),
    ) {
        takes.clear();
        let read = touch.get(world);
        let (pickups, takers, targets, near, specs, actions) =
            read.expect("a match of pickups holds their books");
        for (entity, &id, position, &team, &unit_type, body, tags) in &pickups {
            let spec = specs.get(unit_type).expect("a pickup's type has a spec");
            let action = actions
                .get(spec.action)
                .expect("a pickup's action is loaded");
            let Aim::Unit { filters: aims, .. } = &action.aim else {
                unreachable!("the load lets a pickup's action aim at a unit")
            };
            let layer = body.map_or(Layer::FIRST, |body| body.layer());
            let pickup_tags = tags.map_or(TagSet::NONE, |tags| tags.tags);
            let from = Placed::point(position.get());
            let mut first: Option<(StableId, Allegiance)> = None;
            near.current()
                .visit_near(position.get(), spec.radius.get(), |near| {
                    if first.is_some_and(|(taker, _)| taker < near.id) {
                        return ControlFlow::Continue(());
                    }
                    let Some(unit) = targets.living_at(near.key) else {
                        return ControlFlow::Continue(());
                    };
                    let Ok((taker_body, owner, taker_tags)) = takers.get(near.key) else {
                        return ControlFlow::Continue(());
                    };
                    let blocked = taker_tags
                        .is_some_and(|tags| tags.properties.blocks(ActionKind::Pickup.block()));
                    if taker_body.layer() == layer
                        && !blocked
                        && spec
                            .takers
                            .selects(targets.relation(team, unit.team), unit.tags)
                        && action.usable_by(unit.tags)
                        && aims.selects(targets.relation(unit.team, team), pickup_tags)
                        && targets.reaches(from, spec.radius, &unit)
                    {
                        let owner = Some(owner.player_slot());
                        first = Some((
                            unit.id,
                            Allegiance {
                                team: unit.team,
                                owner,
                            },
                        ));
                    }
                    ControlFlow::Continue(())
                });
            if let Some((taker, allegiance)) = first {
                takes.push(Take {
                    pickup: id,
                    entity,
                    taker,
                    allegiance,
                    action: spec.action,
                    package: action.package,
                });
            }
        }
        if takes.is_empty() {
            return;
        }
        takes.sort_unstable_by_key(|take| take.pickup);
        let now = world.resource::<SimTick>().start();
        world.script_batch(|batch| {
            let ctx = &batch.ctx().clone();
            for take in &*takes {
                let cast = ActionCast {
                    action: take.action,
                    rank: Rank::FIRST,
                    caster: take.taker,
                    allegiance: take.allegiance,
                    package: take.package,
                };
                let reached = ActionTarget::Unit(take.pickup);
                UnslottedCast { cast, reached, now }.run(batch, ctx);
            }
        });
        gone.clear();
        gone.extend(takes.iter().map(|take| take.entity));
        world.remove_units(&gone);
    }
}

impl SimComponent for Pickup {
    const NAME: &'static str = "interaction.pickup";
    type Host = UnitEntity;

    // Of a unit whose type is a pickup's.
    fn check(&self, world: &World, entity: Entity) -> bool {
        let book = world.get_resource::<ById<UnitType, PickupSpec>>();
        world
            .get::<UnitType>(entity)
            .is_some_and(|&unit_type| book.is_some_and(|book| book.get(unit_type).is_some()))
    }
}

impl Replication for Pickup {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentPredicted;
}
