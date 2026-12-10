use bevy_ecs::system::RunSystemOnce;

use super::*;

/// A shift of the local timeline by 100 ticks moves a despawn at tick 5, of an entity the
/// despawn disabled, to tick 105.
#[test]
fn a_shift_of_the_local_timeline_moves_a_despawn_tick() {
    let mut world = World::new();
    world.add_observer(PredictionDespawned::shift_with_local_timeline);
    let despawned = world
        .spawn(PredictionDespawned {
            tick: NetTick::new(5),
        })
        .id();

    world.trigger(LocalTimelineShift { delta: 100 });

    assert_eq!(
        world.get::<PredictionDespawned>(despawned),
        Some(&PredictionDespawned {
            tick: NetTick::new(105)
        })
    );
}

/// A rollback to tick 10 brings back what a prediction despawned after it, and what the server
/// holds whatever its despawn tick; a locally predicted entity despawned at or before it stays
/// disabled.
#[test]
fn a_rollback_undoes_only_the_despawns_it_replays_or_the_server_overrides() {
    let mut world = World::new();
    let [before, at, after] = [9, 10, 11].map(|tick| {
        world
            .spawn((
                LocallyPredicted::Protected { ticks: 0 },
                PredictionDespawned {
                    tick: NetTick::new(tick),
                },
            ))
            .id()
    });
    let server_held = world
        .spawn((
            Predicted,
            Remote,
            PredictionDespawned {
                tick: NetTick::new(9),
            },
        ))
        .id();
    world.insert_resource(Rollback::within(NetTick::new(10), NetTick::new(20), 16).unwrap());

    world
        .run_system_once(PredictionDespawned::undo_for_rollback)
        .unwrap();

    let disabled =
        |world: &World, entity: Entity| world.entity(entity).contains::<PredictionDespawned>();
    assert!(disabled(&world, before));
    assert!(disabled(&world, at));
    assert!(!disabled(&world, after));
    assert!(!disabled(&world, server_held));
}

/// With a rollback window of `w` ticks at tick 100, an entity despawned at `100 - w - 1` can be
/// restored by no rollback and is despawned for good, while one despawned at `100 - w`, the
/// oldest tick a rollback restores, stays.
#[test]
fn a_local_despawn_ends_once_it_leaves_the_rollback_window() {
    let mut world = World::new();
    world.init_resource::<PredictionSetup>();
    world.init_resource::<InputTimelineSetup>();
    let mut timeline = LocalTimeline::default();
    timeline.shift(100);
    world.insert_resource(timeline);
    let window = u32::from(
        world
            .resource::<PredictionSetup>()
            .max_rollback_ticks(world.resource::<InputTimelineSetup>()),
    );
    let mut despawned_at = |tick| {
        world
            .spawn((
                LocallyPredicted::Protected { ticks: 0 },
                PredictionDespawned { tick },
            ))
            .id()
    };
    let gone = despawned_at(NetTick::new(100 - window - 1));
    let kept = despawned_at(NetTick::new(100 - window));
    // Past the window too, a locally predicted entity the server holds, or a pre-spawn, waits
    // for confirmed replication.
    let held = despawned_at(NetTick::new(100 - window - 1));
    let pre_spawned = despawned_at(NetTick::new(100 - window - 1));
    world.entity_mut(held).insert(Predicted);
    world.entity_mut(pre_spawned).insert(PreSpawned::new(1));

    world
        .run_system_once(PredictionDespawned::finalize_local)
        .unwrap();

    assert!(world.get_entity(gone).is_err());
    for stays in [kept, held, pre_spawned] {
        assert!(world.get_entity(stays).is_ok());
    }
}
