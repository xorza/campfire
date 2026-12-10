use bevy_app::{App, FixedMain, FixedUpdate};
use bevy_ecs::entity_disabling::Disabled;
use bevy_replicon::client::confirm_history::ConfirmHistory;
use bevy_replicon::prelude::{RepliconTick, Signature};
use campfire_math::TickRate;
use campfire_net_despawns::DespawnReplicated;
use campfire_net_timeline::internals::TestTimelinePlugins;

use super::*;
use crate::confirmed_tick_map::ConfirmedTickMap;
use crate::fixtures::protocol::CompA;
use crate::pre_spawned_plugin::PreSpawnedPlugin;
use crate::pre_spawned_receiver::PreSpawnedReceiver;
use crate::pre_spawned_receiver_plugin::PreSpawnedReceiverPlugin;

/// A world of the shared plugins alone, as a server's.
fn server_app() -> App {
    let mut app = App::new();
    app.add_plugins(TestTimelinePlugins {
        tick_rate: TickRate::try_from(100).unwrap(),
    });
    app.init_resource::<ComponentRegistry>();
    app.add_plugins(PreSpawnedPlugin);
    app
}

/// A client's world, which lists its pre-spawns.
fn app() -> App {
    let mut app = server_app();
    app.init_resource::<ConfirmedTickMap>();
    app.add_plugins(PreSpawnedReceiverPlugin);
    app
}

#[derive(Resource, Default)]
struct Spawned(Vec<Entity>);

/// Runs `FixedMain` for `ticks` ticks, its `FixedUpdate` spawning `bundle` at the last one.
fn pre_spawn_at(app: &mut App, ticks: u32, bundle: impl Bundle + Clone) -> Entity {
    app.init_resource::<Spawned>();
    let last = NetTick::new(ticks);
    app.add_systems(
        FixedUpdate,
        move |timeline: Res<'_, LocalTimeline>,
              mut spawned: ResMut<'_, Spawned>,
              mut commands: Commands<'_, '_>| {
            if timeline.tick() == last {
                spawned.0.push(commands.spawn(bundle.clone()).id());
            }
        },
    );
    for _ in 0..ticks {
        app.world_mut().run_schedule(FixedMain);
    }
    let spawned = &app.world().resource::<Spawned>().0;
    assert_eq!(spawned.len(), 1);
    spawned[0]
}

/// A client's pre-spawn made in `FixedMain` at tick 3 is signed, and listed at 3 for its expiry,
/// with no link as with one: a link that comes later expires it as its state reaches the tick.
/// So is one that spawns disabled, as a rider made inside its container.
#[test]
fn a_client_pre_spawn_is_listed_for_its_life() {
    let mut app = app();
    let pre_spawned = pre_spawn_at(&mut app, 3, PreSpawned::new(1));
    assert!(app.world().get::<Signature>(pre_spawned).is_some());

    let receiver = app.world().resource::<PreSpawnedReceiver>();
    assert_eq!(receiver.unmatched, [(NetTick::new(3), pre_spawned)]);

    DespawnReplicated.apply(app.world_mut().entity_mut(pre_spawned));
    let receiver = app.world().resource::<PreSpawnedReceiver>();
    assert_eq!(receiver.unmatched, []);

    let mut app = self::app();
    let disabled = pre_spawn_at(&mut app, 3, (PreSpawned::new(2), Disabled));
    assert!(app.world().get::<Signature>(disabled).is_some());
    let receiver = app.world().resource::<PreSpawnedReceiver>();
    assert_eq!(receiver.unmatched, [(NetTick::new(3), disabled)]);
}

/// A client's pre-spawn outside `FixedMain` has no simulated tick, so a rollback could despawn
/// it with no replay that makes it again.
#[test]
#[should_panic(expected = "outside FixedMain, where no tick is simulated")]
fn a_client_pre_spawn_outside_fixed_main_panics() {
    let mut app = app();
    app.world_mut().spawn(PreSpawned::new(1));
}

/// A default hash holds the simulated tick, 5, and no other: the hashes at 4 and 6 differ. A
/// salted one holds its salt too, and a given hash is the hash from the start. The fixture
/// registers no component, so a default hash is that of the tick 5, the count 0, and the salt
/// after its tag 1, or the tag 0 alone.
#[test]
fn a_default_hash_holds_the_simulated_tick() {
    let expected = |salt: Option<u64>| {
        let mut hasher = DomainHasher::new(DEFAULT_HASH_DOMAIN);
        hasher.update(&[5, 0, 0, 0, 0, 0, 0, 0]);
        match salt {
            None => hasher.update(&[0]),
            Some(salt) => hasher.update(&[1]).update(&salt.to_le_bytes()),
        };
        hasher.finish().0
    };
    let hashes = |pre_spawned: PreSpawned, salt| {
        let mut app = app();
        let entity = pre_spawn_at(&mut app, 5, (CompA(1.0), pre_spawned));
        let world = app.world();
        let hash_at = |tick| {
            compute_default_hash(
                world.resource::<ComponentRegistry>(),
                world.components(),
                world.entity(entity).archetype(),
                tick,
                salt,
            )
        };
        let hash = world.get::<PreSpawned>(entity).unwrap().hash();
        assert_eq!(hash, Some(hash_at(NetTick::new(5))));
        assert_eq!(hash, Some(expected(salt)));
        assert_ne!(hash_at(NetTick::new(4)), hash_at(NetTick::new(5)));
        assert_ne!(hash_at(NetTick::new(6)), hash_at(NetTick::new(5)));
        hash
    };
    let unsalted = hashes(PreSpawned::default(), None);
    let salted = hashes(PreSpawned::default_with_salt(7), Some(7));
    assert_ne!(unsalted, salted);

    assert_eq!(PreSpawned::default().hash(), None);
    assert_eq!(PreSpawned::default_with_salt(7).hash(), None);
    assert_eq!(PreSpawned::new(3).hash(), Some(3));
}

#[test]
#[should_panic(expected = "gets a default PreSpawned hash outside FixedMain")]
fn a_default_hash_outside_fixed_main_panics() {
    let mut app = app();
    app.world_mut().spawn(PreSpawned::default());
}

/// A server gives a pre-spawn its signature and lists none, as it keeps the entities it
/// pre-spawns, and takes an explicit hash outside `FixedMain`.
#[test]
fn a_server_signs_its_pre_spawns_and_lists_none() {
    let mut app = server_app();
    let pre_spawned = app.world_mut().spawn(PreSpawned::new(1)).id();
    app.update();

    assert!(app.world().get::<Signature>(pre_spawned).is_some());
    assert!(!app.world().contains_resource::<PreSpawnedReceiver>());
}

/// The first confirmation of a receiver's pre-spawn is its match: it leaves the unmatched ones
/// and gives up its signature, and so does one that a disabling component hides from queries,
/// as a predicted despawn's does.
#[test]
fn a_matched_pre_spawn_leaves_the_unmatched_and_gives_up_its_signature() {
    for disabled in [false, true] {
        let mut app = app();
        let pre_spawned = pre_spawn_at(&mut app, 3, PreSpawned::new(1));
        let world = app.world_mut();
        assert!(world.get::<Signature>(pre_spawned).is_some());
        if disabled {
            world.entity_mut(pre_spawned).insert(Disabled);
        }

        world
            .entity_mut(pre_spawned)
            .insert(ConfirmHistory::new(RepliconTick::new(1)));
        world.flush();

        assert!(
            world.resource::<PreSpawnedReceiver>().unmatched.is_empty(),
            "disabled: {disabled}"
        );
        assert!(
            world.get::<Signature>(pre_spawned).is_none(),
            "disabled: {disabled}"
        );
    }
}
