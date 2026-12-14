use bevy_ecs::change_detection::{CheckChangeTicks, Ref};
use bevy_ecs::change_detection::{DetectChanges, DetectChangesMut, Tick as ChangeTick};
use bevy_ecs::entity::Entity;
use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::lifecycle::Remove;
use bevy_ecs::observer::On;
use bevy_ecs::query::{Allow, QueryState};
use bevy_ecs::system::{Commands, Query, ResMut};
use bevy_ecs::world::{Mut, World};
use campfire_codec::{Binary, Decoded};

use crate::prediction_started::PredictionStarted;
use crate::sim_state::{SimComponent, SimResource};
use crate::stable_id::StableId;
use crate::stable_id::entity_index::EntityIndex;
use crate::stable_id::state_changes::{Removal, StateChanges};
use crate::state_registry::copy_queries::CopyQueries;
use crate::state_registry::state_delta::StateDelta;
use crate::state_registry::{CopyQuery, StateRegistry, take};
use crate::unpredicted::Unpredicted;

/// What a type's copy takes: the world's change tick at the last copy, none for a first copy of
/// every value, and now; the ids gained since, whose every value it takes; and the ids whose
/// component of the type was removed since.
#[derive(Debug)]
pub(super) struct Copying<'a> {
    since: Option<ChangeTick>,
    now: ChangeTick,
    gained: &'a [StableId],
    removed: &'a [Removal],
}

/// The passes of an apply: every value first, then every removal, so a component that requires
/// another, which an insert adds, never puts back one the copied world lacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ApplyPass {
    Values,
    Removals,
}

/// What a component type's copy reads: each entity that holds it, the disabled and the
/// unpredicted among them, as the entity index lists them all, with its stable id.
type Holders<C> =
    QueryState<(&'static StableId, Ref<'static, C>), (Allow<Disabled>, Allow<Unpredicted>)>;

impl StateRegistry {
    /// Marks each state part of `entity` changed, as a predicting client starts to predict the
    /// unit: its parts' change ticks aged while the client held it as sent, which no pass visits,
    /// so each pass that follows changes takes it at once (02-engine-core.md,
    /// Prediction's start marks the unit's state changed).
    pub(crate) fn mark_changed(&self, world: &mut World, entity: Entity) {
        for entry in &self.entries {
            (entry.mark)(world, entity);
        }
    }

    /// Marks the state of each unit a predicting client starts to predict changed, after the
    /// commands that started it.
    pub(crate) fn predicted(
        started: On<'_, '_, PredictionStarted>,
        mut commands: Commands<'_, '_>,
    ) {
        let entity = started.entity;
        commands.queue(move |world: &mut World| {
            world.resource_scope(|world, registry: Mut<'_, Self>| {
                registry.mark_changed(world, entity);
            });
        });
    }

    /// Starts recording the changes of the state of `world` for copies of it, and writes its
    /// whole state into `delta`, which an empty world takes as the base the later changes apply
    /// to.
    pub fn track(&self, world: &mut World, delta: &mut StateDelta) {
        assert!(
            !world.contains_resource::<StateChanges>(),
            "a world records its changes once"
        );
        let changes = StateChanges::new(world.resource::<EntityIndex>());
        world.insert_resource(changes);
        world.add_observer(
            |check: On<'_, '_, CheckChangeTicks>, mut changes: ResMut<'_, StateChanges>| {
                changes.check_ticks(check.present_tick());
            },
        );
        // A query names the marker of the unpredicted, which only a predicting world registers.
        world.register_component::<Unpredicted>();
        let mut queries = CopyQueries::default();
        for (at, entry) in self.entries.iter().enumerate() {
            (entry.watch)(world, u16::try_from(at).expect("the types fit u16"));
            queries.push(entry.copy_query.map(|make| make(world)));
        }
        world.insert_resource(queries);
        self.changes(world, delta);
    }

    /// Starts the record of the changes of `world`'s state again, which `track` started, and
    /// writes its whole state into `delta`, as `track` does: a load in place despawns ids and
    /// restores them again, which no delta follows, so a copy starts again from an empty world.
    pub fn track_again(&self, world: &mut World, delta: &mut StateDelta) {
        assert!(
            world.contains_resource::<StateChanges>(),
            "a world records its changes again once it records them"
        );
        let changes = StateChanges::new(world.resource::<EntityIndex>());
        world.insert_resource(changes);
        self.changes(world, delta);
    }

    /// Writes into `delta`, which is cleared first, the state of `world` that changed since the
    /// last copy, or since `track`, and starts recording again. A value counts as changed when
    /// its change tick is newer than the last copy's, so every write of state marks its change.
    pub fn changes(&self, world: &mut World, delta: &mut StateDelta) {
        let now = world.change_tick();
        world.resource_scope(|world, mut changes: Mut<'_, StateChanges>| {
            world.resource_scope(|world, mut queries: Mut<'_, CopyQueries>| {
                changes.settle(world.resource::<EntityIndex>());
                delta.clear();
                delta.lost.extend_from_slice(changes.lost());
                delta.gained.extend_from_slice(changes.gained());
                for (at, entry) in self.entries.iter().enumerate() {
                    let copying = Copying {
                        since: changes.since(),
                        now,
                        gained: &delta.gained,
                        removed: changes.removed(u16::try_from(at).expect("the types fit u16")),
                    };
                    (entry.copy)(world, &copying, queries.get_mut(at), &mut delta.bytes);
                    delta.end_section();
                }
            });
            changes.restart(now);
        });
        // Every write after the copy is newer than its tick.
        world.increment_change_tick();
    }

    /// Makes `world`, a copy of another world's state, follow the changes `delta` holds: it
    /// despawns the ids lost, spawns those gained, writes each changed value, then removes each
    /// removed component.
    pub fn apply(&self, delta: &StateDelta, world: &mut World) {
        assert_eq!(
            delta.sections(),
            self.entries.len(),
            "a delta of this registry's types"
        );
        for &id in &delta.lost {
            let entity = world
                .resource::<EntityIndex>()
                .get(id)
                .expect("a copy holds each id its world lost");
            world.despawn(entity);
        }
        for &id in &delta.gained {
            world.spawn(id);
        }
        for pass in [ApplyPass::Values, ApplyPass::Removals] {
            for (at, entry) in self.entries.iter().enumerate() {
                (entry.apply)(world, delta.section(at), pass);
            }
        }
    }
}

pub(super) fn copy_query<C: SimComponent>(world: &mut World) -> Box<CopyQuery> {
    let holders: Holders<C> = world.query_filtered();
    Box::new(holders)
}

pub(super) fn copy_component<C: SimComponent>(
    world: &mut World,
    copying: &Copying<'_>,
    query: Option<&mut CopyQuery>,
    out: &mut Vec<u8>,
) {
    let holders = query
        .and_then(|query| query.downcast_mut::<Holders<C>>())
        .expect("a component type copies through its own query");
    let changed = holders.iter(world).filter(|(id, value)| {
        let changed = copying
            .since
            .is_none_or(|since| value.last_changed().is_newer_than(since, copying.now));
        changed || copying.gained.binary_search(id).is_ok()
    });
    let index = world.resource::<EntityIndex>();
    let removed = copying.removed.iter().filter(|removal| {
        index
            .get(removal.id)
            .is_some_and(|entity| !world.entity(entity).contains::<C>())
    });
    let values = changed.map(|(&id, value)| (id, Some(value.into_inner())));
    Binary::encode_each_to(values.chain(removed.map(|removal| (removal.id, None))), out);
}

pub(super) fn apply_component<C: SimComponent>(
    world: &mut World,
    mut body: &[u8],
    pass: ApplyPass,
) {
    while !body.is_empty() {
        let Decoded {
            value: (id, value),
            rest,
        } = take::<(StableId, Option<C>)>(body).expect("a delta decodes");
        body = rest;
        let entity = world
            .resource::<EntityIndex>()
            .get(id)
            .expect("a copy holds each id a delta names");
        match (pass, value) {
            // An insert over a held value puts back each component it requires that is gone,
            // which the copied world may have removed in an earlier delta.
            (ApplyPass::Values, Some(value)) => {
                let mut unit = world.entity_mut(entity);
                if unit.contains::<C>() {
                    unit.modify_component(|held: &mut C| *held = value);
                } else {
                    unit.insert(value);
                }
            }
            (ApplyPass::Removals, None) => drop(world.entity_mut(entity).remove::<C>()),
            (ApplyPass::Values, None) | (ApplyPass::Removals, Some(_)) => {}
        }
    }
}

/// Marks `entity`'s `C` changed, when it holds one: a change tick its passes take as a write.
pub(super) fn mark_component<C: SimComponent>(world: &mut World, entity: Entity) {
    let Some(id) = world.component_id::<C>() else {
        return;
    };
    if let Ok(mut held) = world.get_entity_mut(entity)
        && let Ok(mut part) = held.get_mut_by_id(id)
    {
        part.set_changed();
    }
}

pub(super) fn watch_component<C: SimComponent>(world: &mut World, entry: u16) {
    // A removal from an entity the default filters hide, a rider's or an unpredicted unit's,
    // counts as any other.
    world.add_observer(
        move |removed: On<'_, '_, Remove<C>>,
              ids: Query<'_, '_, &StableId, (Allow<Disabled>, Allow<Unpredicted>)>,
              mut changes: ResMut<'_, StateChanges>| {
            if let Ok(&id) = ids.get(removed.entity) {
                changes.remove(Removal { entry, id });
            }
        },
    );
}

pub(super) fn copy_resource<R: SimResource>(
    world: &mut World,
    copying: &Copying<'_>,
    _: Option<&mut CopyQuery>,
    out: &mut Vec<u8>,
) {
    match world.get_resource_ref::<R>() {
        None => Binary::encode_into(&None::<&R>, out),
        Some(value)
            if copying
                .since
                .is_none_or(|since| value.last_changed().is_newer_than(since, copying.now)) =>
        {
            Binary::encode_into(&Some(&*value), out);
        }
        Some(_) => {}
    }
}

pub(super) fn apply_resource<R: SimResource>(world: &mut World, body: &[u8], pass: ApplyPass) {
    if pass == ApplyPass::Removals || body.is_empty() {
        return;
    }
    let Decoded { value, rest } = take::<Option<R>>(body).expect("a delta decodes");
    debug_assert!(
        rest.is_empty(),
        "a resource's section holds its value alone"
    );
    match value {
        Some(value) => world.insert_resource(value),
        None => drop(world.remove_resource::<R>()),
    }
}
