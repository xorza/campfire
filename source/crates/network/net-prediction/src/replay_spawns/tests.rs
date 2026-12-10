use bevy_app::{App, FixedMain, FixedUpdate};
use bevy_ecs::system::RunSystemOnce;
use campfire_math::TickRate;
use campfire_net_connection::RemoteId;
use campfire_net_core::PeerId;
use campfire_net_timeline::internals::TestTimelinePlugins;

use super::*;
use crate::rollback_window::RollbackWindow;

/// A world with the state the systems read, its timeline at tick 20.
fn spawns_world() -> World {
    let mut world = World::new();
    world.insert_resource(LocalTimeline::default());
    world.resource_mut::<LocalTimeline>().shift(20);
    world.insert_resource(PredictionSetup::default());
    world.init_resource::<ReplaySpawns>();
    world.init_resource::<RollbackCheck>();
    world.add_observer(ReplaySpawns::list_locally_predicted);
    world
}

/// An entity both pre-spawned and locally predicted is listed once, in tick order, and its
/// despawn takes it off the list.
#[test]
fn an_entity_is_listed_once_for_the_replay_and_leaves_as_it_despawns() {
    let mut world = World::new();
    let [a, b] = core::array::from_fn(|_| world.spawn_empty().id());
    let mut spawns = ReplaySpawns::default();
    spawns.list(NetTick::new(7), a);
    spawns.list(NetTick::new(5), b);
    spawns.list(NetTick::new(7), a);
    assert_eq!(spawns.despawn, [(NetTick::new(5), b), (NetTick::new(7), a)]);
    spawns.forget(b);
    assert_eq!(spawns.despawn, [(NetTick::new(7), a)]);
}

/// A receiver's pre-spawn made in `FixedMain` at tick 3 is listed at 3, for the rollbacks that
/// despawn it, and so is one that spawns disabled, as a rider made inside its container.
#[test]
fn a_receivers_pre_spawn_is_listed_at_its_tick_disabled_or_not() {
    #[derive(Resource, Default)]
    struct Spawned(Vec<Entity>);
    let mut app = App::new();
    app.add_plugins(TestTimelinePlugins {
        tick_rate: TickRate::try_from(100).unwrap(),
    });
    app.init_resource::<ReplaySpawns>();
    app.init_resource::<Spawned>();
    app.add_observer(ReplaySpawns::list_pre_spawn);
    let server = RemoteId(PeerId::Server);
    app.world_mut()
        .spawn((Client, server, Connected, ReplicationReceiver));
    app.add_systems(
        FixedUpdate,
        |timeline: Res<'_, LocalTimeline>,
         mut spawned: ResMut<'_, Spawned>,
         mut commands: Commands<'_, '_>| {
            if timeline.tick() == NetTick::new(3) {
                spawned.0.push(commands.spawn(PreSpawned::new(1)).id());
                spawned
                    .0
                    .push(commands.spawn((PreSpawned::new(2), Disabled)).id());
            }
        },
    );
    for _ in 0..3 {
        app.world_mut().run_schedule(FixedMain);
    }
    let &[plain, disabled] = &*app.world().resource::<Spawned>().0 else {
        panic!("two pre-spawns made");
    };
    assert_eq!(
        app.world().resource::<ReplaySpawns>().despawn,
        [(NetTick::new(3), plain), (NetTick::new(3), disabled)]
    );
}

/// The protections stay in tick order whatever order their entities spawn in: at tick 20, a
/// protection of 9 ticks spawned first sorts after one of 3 ticks spawned next.
#[test]
fn the_protections_stay_in_tick_order() {
    let mut world = spawns_world();
    let protected = |ticks| LocallyPredicted::Protected { ticks };
    let long = world.spawn(protected(9)).id();
    let short = world.spawn(protected(3)).id();

    assert_eq!(
        world.resource::<ReplaySpawns>().protected,
        [(NetTick::new(23), short), (NetTick::new(29), long)]
    );
}

/// Both lists hold ticks of the local timeline, and move with it: a shift of 100 moves tick 5
/// to 105 and tick 7 to 107.
#[test]
fn a_shift_of_the_local_timeline_moves_both_lists() {
    let mut world = spawns_world();
    world.add_observer(ReplaySpawns::shift_with_local_timeline);
    let entity = world.spawn_empty().id();
    *world.resource_mut::<ReplaySpawns>() = ReplaySpawns {
        despawn: vec![(NetTick::new(5), entity)],
        protected: vec![(NetTick::new(7), entity)],
    };

    world.trigger(LocalTimelineShift { delta: 100 });

    let spawns = world.resource::<ReplaySpawns>();
    assert_eq!(spawns.despawn, [(NetTick::new(105), entity)]);
    assert_eq!(spawns.protected, [(NetTick::new(107), entity)]);
}

/// A locally predicted entity that spawned before the oldest tick a rollback may restore leaves
/// the despawn list: with a bound of 4 ticks at tick 20, that is tick 16.
#[test]
fn the_lists_are_pruned_to_the_rollback_window() {
    let mut world = spawns_world();
    world
        .resource_mut::<PredictionSetup>()
        .rollback_setup
        .max_rollback_ticks = 4;
    world.insert_resource(InputTimelineSetup::default());
    let entities = [1, 16, 17].map(|tick| (NetTick::new(tick), world.spawn_empty().id()));
    // Protections ending at ticks 15, 16 and 17: the one before tick 16 ends, rolled back
    // again, the other two stay; one ended for a unit gone ends with nothing to roll back.
    let protected =
        [15, 16, 17].map(|tick| (NetTick::new(tick), world.spawn(DisableRollback).id()));
    let gone = world.spawn_empty().id();
    world
        .commands()
        .entity(gone)
        .queue_silenced(DespawnReplicated);
    world.flush();
    let mut protections = vec![(NetTick::new(14), gone)];
    protections.extend(protected);
    *world.resource_mut::<ReplaySpawns>() = ReplaySpawns {
        despawn: entities.to_vec(),
        protected: protections,
    };

    world.run_system_once(ReplaySpawns::prune).unwrap();

    let spawns = world.resource::<ReplaySpawns>();
    assert_eq!(spawns.despawn, entities[1..]);
    assert_eq!(spawns.protected, protected[1..]);
    let disabled = protected.map(|(_, entity)| world.entity(entity).contains::<DisableRollback>());
    assert_eq!(disabled, [false, true, true]);
}

/// A rollback to tick 10 keeps a protection until tick 15 when it is the policy's or a timeline
/// switch's, and ends it when it is a snapshot's, which ends every one.
#[test]
fn only_a_snapshot_rollback_ends_spawn_protections() {
    let window = RollbackWindow {
        now: NetTick::new(20),
        max_ticks: 16,
    };
    for (kind, protected) in [
        (RollbackKind::Policy, true),
        (RollbackKind::Switch, true),
        (RollbackKind::Snapshot, false),
    ] {
        let mut world = spawns_world();
        let entity = world.spawn_empty().id();
        world.resource_mut::<ReplaySpawns>().protected = vec![(NetTick::new(15), entity)];
        let request = window.request(NetTick::new(10), kind).unwrap();
        world.insert_resource(request.rollback);
        world.insert_resource(RollbackCheck::Rollback(request));

        world.run_system_once(ReplaySpawns::begin).unwrap();

        assert_eq!(
            world.entity(entity).contains::<DisableRollback>(),
            protected,
            "{kind:?}"
        );
        assert_eq!(
            world.resource::<ReplaySpawns>().protected.len(),
            usize::from(protected),
            "{kind:?}"
        );
    }
}

/// A rollback to tick 10 despawns what spawned after it, at tick 11, and keeps what spawned at
/// or before it listed, and what a protection past the tick covers: that one stays listed and
/// alive, out of the rollback.
#[test]
fn a_rollback_despawns_what_spawned_after_its_tick_but_the_protected() {
    let mut world = spawns_world();
    let [at, after, kept] = core::array::from_fn(|_| world.spawn_empty().id());
    *world.resource_mut::<ReplaySpawns>() = ReplaySpawns {
        despawn: vec![
            (NetTick::new(10), at),
            (NetTick::new(11), after),
            (NetTick::new(12), kept),
        ],
        protected: vec![(NetTick::new(10), at), (NetTick::new(14), kept)],
    };
    world.insert_resource(Rollback::within(NetTick::new(10), NetTick::new(20), 16).unwrap());

    world.run_system_once(ReplaySpawns::begin).unwrap();
    world.flush();

    let spawns = world.resource::<ReplaySpawns>();
    assert_eq!(
        spawns.despawn,
        [(NetTick::new(10), at), (NetTick::new(12), kept)]
    );
    assert_eq!(spawns.protected, [(NetTick::new(14), kept)]);
    assert!(world.get_entity(after).is_err());
    let disabled = [at, kept].map(|entity| world.entity(entity).contains::<DisableRollback>());
    assert_eq!(disabled, [false, true]);
}

/// Only `FixedMain` is replayed, so a replayed spawn outside it would be despawned by a rollback
/// with no replay that makes it again.
#[test]
#[should_panic(expected = "is locally predicted as replayed outside FixedMain")]
fn a_replayed_spawn_outside_fixed_main_panics() {
    let mut world = spawns_world();
    world.spawn(LocallyPredicted::Replayed);
}
