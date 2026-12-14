use std::any::TypeId;
use std::num::NonZeroU32;

use bevy_ecs::change_detection::{DetectChangesMut, Tick as ChangeTick};
use bevy_ecs::component::Component;
use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::resource::Resource;
use blake3::Hasher;
use campfire_common::SegmentSeed;
use campfire_common::Tick;
use campfire_math::{Num, Vec3};
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use super::*;
use crate::host_rule::{Either, HostRule, OnAny};
use crate::id_allocator::IdAllocator;
use crate::match_rate::MatchRate;
use crate::prediction_started::PredictionStarted;
use crate::sim_tick::SimTick;
use crate::sim_world::SimWorld;
use crate::sim_world_builder::SimWorldBuilder;
use crate::stable_id::state_changes::StateChanges;
use crate::state_registry::restore::read_section;
use crate::state_registry::state_delta::StateDelta;
use crate::unpredicted::Unpredicted;

#[derive(Component, Debug, Clone, Copy, Serialize, Deserialize)]
struct Life(Num);

impl SimComponent for Life {
    const NAME: &'static str = "test.life";
    type Host = OnAny;

    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

#[derive(Component, Debug, Clone, Copy, Serialize, Deserialize)]
struct Position(Vec3);

impl SimComponent for Position {
    const NAME: &'static str = "test.position";
    type Host = OnAny;

    /// The tests' rule, which reads another type: a unit that stands somewhere has life.
    fn check(&self, world: &World, entity: Entity) -> bool {
        world.get::<Life>(entity).is_some()
    }
}

/// Stands for a component the network layer adds, which is not state.
#[derive(Component, Debug)]
struct Replicated;

fn new_world() -> World {
    let mut world = World::new();
    world.init_resource::<EntityIndex>();
    world.init_resource::<IdAllocator>();
    world
}

fn registry() -> StateRegistry {
    types().build()
}

/// The types of `registry`, to register more.
fn types() -> StateRegistryBuilder {
    let mut types = StateRegistry::builder();
    types.register_component::<Position>();
    types.register_component::<Life>();
    types
}

fn allocate(world: &mut World) -> StableId {
    world.resource_mut::<IdAllocator>().allocate()
}

fn life(value: i64) -> Life {
    Life(Num::from_int(value).unwrap())
}

fn position(x: i64) -> Position {
    Position(Vec3::new(Num::from_int(x).unwrap(), Num::ZERO, Num::ZERO))
}

fn by_type(world: &World) -> Vec<TypeHash> {
    let mut per_type = Vec::new();
    registry().hash_by_type(world, &mut per_type);
    per_type
}

fn changed_types(before: &[TypeHash], after: &[TypeHash]) -> Vec<&'static str> {
    before
        .iter()
        .zip(after)
        .filter(|(b, a)| b.hash != a.hash)
        .map(|(b, _)| b.name)
        .collect()
}

/// Two entities, spawned in id order with all components at once.
fn plain_world() -> World {
    let mut world = new_world();
    let first = allocate(&mut world);
    let second = allocate(&mut world);
    world.spawn((first, life(10), position(1)));
    world.spawn((second, life(20)));
    world
}

/// The same state built another way: a non-sim entity first, the second id spawned first, and
/// components inserted one by one in another order.
fn shuffled_world() -> World {
    let mut world = new_world();
    world.spawn(Replicated);
    let first = allocate(&mut world);
    let second = allocate(&mut world);
    world.spawn(second).insert(life(20));
    world.spawn(first).insert(position(1)).insert(life(10));
    world
}

/// A despawned id, an entity with no registered component, and extreme values, of an entity out
/// of the world, as a rider is.
fn varied_world() -> World {
    let mut world = plain_world();
    world.insert_resource(SimTick::new(Tick::new(7)));
    let gone = allocate(&mut world);
    let gone = world.spawn((gone, life(5))).id();
    world.despawn(gone);
    let bare = allocate(&mut world);
    world.spawn((bare, Replicated));
    let extreme = allocate(&mut world);
    world.spawn((
        extreme,
        Life(Num::MIN),
        Position(Vec3::new(Num::MAX, Num::MIN, Num::EPSILON)),
        Disabled,
    ));
    world
}

fn snapshot(world: &World) -> Vec<u8> {
    let mut bytes = Vec::new();
    registry().snapshot(world, &mut bytes);
    bytes
}

fn restore(bytes: &[u8]) -> Result<World, SnapshotError> {
    let mut world = World::new();
    registry().restore(bytes, &mut world)?;
    Ok(world)
}

/// A snapshot framed by hand from (name, body) pairs.
fn frame(sections: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut bytes = SNAPSHOT_TAG.to_vec();
    bytes.extend_from_slice(&StateRegistry::DATA_VERSION.to_le_bytes());
    for (name, body) in sections {
        bytes.extend_from_slice(&u32::try_from(name.len()).unwrap().to_le_bytes());
        bytes.extend_from_slice(name.as_bytes());
        bytes.extend_from_slice(&u64::try_from(body.len()).unwrap().to_le_bytes());
        bytes.extend_from_slice(body);
    }
    bytes
}

/// The body of the section `name` of `snapshot`, which holds one.
fn section<'a>(snapshot: &'a [u8], name: &str) -> &'a [u8] {
    let mut rest = &snapshot[SNAPSHOT_TAG.len() + VERSION_BYTES..];
    loop {
        let section = read_section(rest).unwrap();
        if section.name == name.as_bytes() {
            return section.body;
        }
        rest = section.rest;
    }
}

fn encoded<T: Serialize>(values: &[T]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| Binary::encode(value))
        .collect()
}

#[test]
fn types_hash_in_name_order() {
    let names: Vec<_> = by_type(&plain_world()).iter().map(|t| t.name).collect();
    assert_eq!(
        names,
        [
            "sim.entities",
            "sim.id_allocator",
            "sim.position",
            "sim.tick",
            "test.life",
            "test.position"
        ]
    );
}

#[test]
fn a_test_build_names_each_part_of_an_archetype() {
    let world = plain_world();
    let entity = world.resource::<EntityIndex>().iter().next().unwrap().1;
    let unit = world.entity(entity);
    let mut names: Vec<_> = unit
        .archetype()
        .iter_components()
        .map(|id| {
            let name = world.components().get_name(id).unwrap();
            name.shortname().to_string()
        })
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["Life", "Position", "StableId"]);
}

#[test]
fn build_order_does_not_matter() {
    let registry = registry();
    assert_eq!(
        registry.hash(&plain_world()),
        registry.hash(&shuffled_world())
    );
    assert_eq!(snapshot(&plain_world()), snapshot(&shuffled_world()));
}

#[test]
fn one_changed_field_changes_only_its_type() {
    let mut world = shuffled_world();
    let before = by_type(&world);
    let entity = world.resource::<EntityIndex>().iter().next().unwrap().1;
    world.get_mut::<Life>(entity).unwrap().0 += Num::EPSILON;
    assert_eq!(changed_types(&before, &by_type(&world)), ["test.life"]);
}

#[test]
fn non_sim_components_change_nothing() {
    let mut world = plain_world();
    let before = registry().hash(&world);
    let entities: Vec<_> = world
        .resource::<EntityIndex>()
        .iter()
        .map(|(_, e)| e)
        .collect();
    for entity in entities {
        world.entity_mut(entity).insert(Replicated);
    }
    world.spawn(Replicated);
    assert_eq!(registry().hash(&world), before);
}

#[test]
fn allocator_and_entity_list_are_hashed() {
    let mut world = plain_world();
    let before = by_type(&world);
    allocate(&mut world);
    assert_eq!(
        changed_types(&before, &by_type(&world)),
        ["sim.id_allocator"]
    );

    let before = by_type(&world);
    let bare = allocate(&mut world);
    world.spawn(bare);
    assert_eq!(
        changed_types(&before, &by_type(&world)),
        ["sim.entities", "sim.id_allocator"]
    );
}

#[test]
fn a_digest_is_blake3_over_its_domain_and_its_bytes() {
    let mut hasher = Hasher::new_derive_key("campfire/digest/v1");
    hasher.update(b"abc");
    assert_eq!(
        StateRegistry::digest(b"abc").as_bytes(),
        hasher.finalize().as_bytes()
    );
    assert_ne!(StateRegistry::digest(b""), registry().hash(&varied_world()));
}

#[test]
fn snapshot_restores_the_same_state() {
    let mut original = varied_world();
    let bytes = snapshot(&original);
    // A snapshot's state hash is the one its state hashes to.
    assert_eq!(
        registry().snapshot(&original, &mut Vec::new()),
        registry().hash(&original)
    );
    // The data version follows the tag, four bytes little-endian; one past this release's is
    // another release's format, refused with both numbers before any type is read, and a
    // snapshot that ends at its tag is cut short.
    let version = SNAPSHOT_TAG.len()..SNAPSHOT_TAG.len() + 4;
    assert_eq!(
        bytes[version.clone()],
        StateRegistry::DATA_VERSION.to_le_bytes()
    );
    let mut other = bytes.clone();
    other[version].copy_from_slice(&(StateRegistry::DATA_VERSION + 1).to_le_bytes());
    assert_eq!(
        restore(&other).err(),
        Some(SnapshotError::OtherVersion {
            found: StateRegistry::DATA_VERSION + 1,
            read: StateRegistry::DATA_VERSION,
        })
    );
    assert_eq!(restore(SNAPSHOT_TAG).err(), Some(SnapshotError::Truncated));
    // A type's section holds each holder's id and value, in id order: the entity out of the
    // world is in it, and the despawned id 2 and the entity 3 with no life are not. A type no
    // entity holds has an empty one.
    let ids = [0, 1, 3, 4].map(StableId::new);
    assert_eq!(section(&bytes, ENTITIES), encoded(&ids));
    assert_eq!(
        section(&bytes, Life::NAME),
        encoded(&[
            (ids[0], life(10)),
            (ids[1], life(20)),
            (ids[3], Life(Num::MIN))
        ])
    );
    assert_eq!(
        section(&bytes, Position::NAME),
        encoded(&[
            (ids[0], position(1)),
            (
                ids[3],
                Position(Vec3::new(Num::MAX, Num::MIN, Num::EPSILON))
            )
        ])
    );
    assert!(section(&bytes, "sim.position").is_empty());
    let mut restored = restore(&bytes).unwrap();
    assert_eq!(registry().hash(&restored), registry().hash(&original));
    // A restore gives the hash of the state it restored, the snapshot's own.
    let mut again = World::new();
    assert_eq!(
        registry().restore(&bytes, &mut again),
        Ok(registry().hash(&original))
    );
    assert_eq!(snapshot(&restored), bytes);
    // The entity out of the world comes back whole.
    let extreme = restored.entity_of(StableId::new(4)).unwrap();
    assert_eq!(
        restored.get::<Life>(extreme).map(|life| life.0),
        Some(Num::MIN)
    );
    // The allocator continues where the original would.
    assert_eq!(allocate(&mut restored), allocate(&mut original));
}

#[test]
fn every_truncation_is_refused() {
    let bytes = snapshot(&varied_world());
    for len in 0..bytes.len() {
        assert!(restore(&bytes[..len]).is_err(), "truncated to {len} bytes");
    }
}

#[test]
fn corruption_never_panics_and_what_restores_snapshots_to_the_same_bytes() {
    let bytes = snapshot(&varied_world());
    for at in 0..bytes.len() {
        for flip in [0x01, 0x80, 0xFF] {
            let mut corrupt = bytes.clone();
            corrupt[at] ^= flip;
            // A flip that restores must be a state of its own: no two byte strings restore to one
            // state.
            if let Ok(world) = restore(&corrupt) {
                assert_eq!(
                    snapshot(&world),
                    corrupt,
                    "byte {at} flipped by {flip:#04x}"
                );
            }
        }
    }
}

/// The error of a position on an entity with no life, of the first id.
const UNHEALTHY: SnapshotError = SnapshotError::Invalid {
    ty: "test.position",
    id: Some(StableId::new(0)),
};

#[test]
fn flawed_snapshots_are_refused() {
    let names = [
        "sim.entities",
        "sim.id_allocator",
        "test.life",
        "test.position",
    ];
    // Sim positions and the tick play no part in these flaws: every case has none and tick 0.
    let at_tick = |bodies: [Vec<u8>; 4], tick: Option<u64>| -> Vec<u8> {
        let mut sections: Vec<_> = names.iter().copied().zip(bodies).collect();
        sections.insert(2, ("sim.position", Vec::new()));
        sections.insert(3, ("sim.tick", Binary::encode(&tick)));
        frame(&sections)
    };
    let with = |bodies| at_tick(bodies, Some(0));
    let allocator = |next: u64| Binary::encode(&Some(next));
    let valid = with([encoded(&[0_u64, 1]), allocator(2), Vec::new(), Vec::new()]);
    assert!(restore(&valid).is_ok());
    // A named id lies past every id the allocator hands out, which need not have issued it.
    let beyond = encoded(&[0_u64, 1, StableId::MATCH.get()]);
    assert!(restore(&with([beyond, allocator(2), Vec::new(), Vec::new()])).is_ok());

    let cases = [
        (b"not a snapshot".to_vec(), SnapshotError::NotSnapshot),
        ([valid.as_slice(), &[0]].concat(), SnapshotError::Trailing),
        (valid[..valid.len() - 1].to_vec(), SnapshotError::Truncated),
        (
            frame(&[("sim.entities", Vec::new())]),
            SnapshotError::TypesDiffer,
        ),
        (
            with([encoded(&[1_u64, 0]), allocator(2), Vec::new(), Vec::new()]),
            SnapshotError::NotCanonical,
        ),
        (
            with([
                encoded(&[0_u64]),
                allocator(2),
                encoded(&[(1_u64, life(1))]),
                Vec::new(),
            ]),
            SnapshotError::UnknownEntity,
        ),
        (
            with([
                encoded(&[0_u64]),
                allocator(1),
                Vec::new(),
                encoded(&[(0_u64, position(1))]),
            ]),
            UNHEALTHY,
        ),
        (
            with([encoded(&[0_u64, 1]), allocator(1), Vec::new(), Vec::new()]),
            SnapshotError::AllocatorBehind,
        ),
        (
            with([
                Vec::new(),
                [allocator(2), vec![0]].concat(),
                Vec::new(),
                Vec::new(),
            ]),
            SnapshotError::Trailing,
        ),
        // The sim's own resources, recorded absent.
        (
            at_tick([Vec::new(), allocator(0), Vec::new(), Vec::new()], None),
            SnapshotError::Missing("sim.tick"),
        ),
        (
            with([Vec::new(), vec![0], Vec::new(), Vec::new()]),
            SnapshotError::Missing("sim.id_allocator"),
        ),
        (
            with([vec![0xFF], allocator(2), Vec::new(), Vec::new()]),
            // One byte with the continuation bit set: the varint of an id ends early.
            SnapshotError::Truncated,
        ),
        (
            with([vec![0x81, 0x00], allocator(2), Vec::new(), Vec::new()]),
            // Id 1 as an over-long varint, which no snapshot writes.
            SnapshotError::NotCanonical,
        ),
    ];
    for (bytes, expected) in cases {
        assert_eq!(
            restore(&bytes).err(),
            Some(expected.clone()),
            "{expected:?}"
        );
    }

    // "test.extra" sorts between the others; "zz.last" sorts after all of them.
    let registers: [fn(&mut StateRegistryBuilder); 2] = [Extra::register, Last::register];
    for extra in registers {
        let mut wider = types();
        extra(&mut wider);
        let wider = wider.build();
        let mut world = World::new();
        assert_eq!(
            wider.restore(&valid, &mut world).err(),
            Some(SnapshotError::TypesDiffer)
        );
        let mut wider_snapshot = Vec::new();
        wider.snapshot(&new_world(), &mut wider_snapshot);
        assert_eq!(
            restore(&wider_snapshot).err(),
            Some(SnapshotError::TypesDiffer)
        );
    }
}

/// The kind of entity in the host tests: one with life.
#[derive(Debug)]
struct Healthy;

impl HostRule for Healthy {
    fn holds(world: &World, entity: Entity) -> bool {
        world.get::<Life>(entity).is_some()
    }

    fn kinds(kinds: &mut Vec<TypeId>) -> bool {
        kinds.push(TypeId::of::<Self>());
        true
    }
}

#[derive(Component, Debug, Serialize, Deserialize)]
struct Armor;

impl SimComponent for Armor {
    const NAME: &'static str = "test.armor";
    type Host = Healthy;

    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

#[derive(Component, Debug, Serialize, Deserialize)]
struct Mark;

impl SimComponent for Mark {
    const NAME: &'static str = "test.mark";
    type Host = OnAny;

    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

#[test]
fn a_value_off_its_kind_or_without_a_part_its_holder_needs_fails_its_restore() {
    // Armor sits on an entity with life alone, its own `Host`; a mark too, as `host` says of a
    // type whose own host is any; and armor needs a position beside it.
    let mut hosts = types();
    hosts.register_component::<Armor>();
    hosts.register_component::<Mark>();
    hosts.host::<Mark, Healthy>();
    hosts.require::<Armor, Position>();
    let hosts = hosts.build();
    // A kind's rule names its kind; one of two kinds names both; any entity names none.
    let mut kinds = Vec::new();
    assert!(!OnAny::kinds(&mut kinds) && kinds.is_empty());
    assert!(Either::<Healthy, Healthy>::kinds(&mut kinds));
    assert_eq!(kinds, [TypeId::of::<Healthy>(); 2]);
    assert!(!Either::<Healthy, OnAny>::kinds(&mut Vec::new()));
    let restores = |build: fn(&mut World, StableId)| {
        let mut world = new_world();
        world.init_resource::<SimTick>();
        let id = allocate(&mut world);
        build(&mut world, id);
        let mut bytes = Vec::new();
        hosts.snapshot(&world, &mut bytes);
        hosts.restore(&bytes, &mut World::new()).err()
    };
    // Each names the one entity, the first id.
    let id = StableId::new(0);
    assert_eq!(
        restores(|world, id| {
            world.spawn((id, life(1), position(0), Armor, Mark));
        }),
        None
    );
    assert_eq!(
        restores(|world, id| {
            world.spawn((id, Armor));
        }),
        Some(SnapshotError::WrongHost {
            ty: Armor::NAME,
            id
        })
    );
    assert_eq!(
        restores(|world, id| {
            world.spawn((id, life(1), Armor));
        }),
        Some(SnapshotError::Lacks {
            holder: Armor::NAME,
            needs: Position::NAME,
            id
        })
    );
    assert_eq!(
        restores(|world, id| {
            world.spawn((id, Mark));
        }),
        Some(SnapshotError::WrongHost { ty: Mark::NAME, id })
    );
    // A rule another module checks names the entity it finds, or none for the whole match.
    let ruled = |check: fn(&World) -> Result<(), Breach>| {
        let mut ruled = types();
        ruled.register_component::<Armor>();
        ruled.add_check::<Armor>(check);
        let ruled = ruled.build();
        let mut world = new_world();
        world.init_resource::<SimTick>();
        let id = allocate(&mut world);
        world.spawn((id, life(1), position(0), Armor));
        let mut bytes = Vec::new();
        ruled.snapshot(&world, &mut bytes);
        ruled.restore(&bytes, &mut World::new()).err()
    };
    let armored = |world: &World| {
        let index = world.resource::<EntityIndex>();
        let armored = index
            .iter()
            .find(|&(_, entity)| world.get::<Armor>(entity).is_some());
        Err(Breach::Entity(armored.unwrap().1))
    };
    assert_eq!(
        ruled(armored),
        Some(SnapshotError::Invalid {
            ty: Armor::NAME,
            id: Some(id)
        })
    );
    assert_eq!(
        ruled(|_| Err(Breach::Match)),
        Some(SnapshotError::Invalid {
            ty: Armor::NAME,
            id: None
        })
    );
    assert_eq!(ruled(|_| Ok(())), None);
}

#[test]
fn a_resource_the_snapshot_lacks_is_refused() {
    // A world without `Extra` snapshots it as absent, and every state holds each resource, so no
    // world restores it: no system meets the resource missing.
    let mut with_extra = types();
    Extra::register(&mut with_extra);
    let with_extra = with_extra.build();
    let mut plain = plain_world();
    plain.init_resource::<SimTick>();
    let mut bytes = Vec::new();
    with_extra.snapshot(&plain, &mut bytes);
    let mut world = World::new();
    world.insert_resource(Extra);
    let refused = with_extra.restore(&bytes, &mut world).err();
    assert_eq!(refused, Some(SnapshotError::Missing(Extra::NAME)));
}

#[derive(Resource, Debug, Serialize, Deserialize)]
struct Extra;

impl SimResource for Extra {
    const NAME: &'static str = "test.extra";

    fn check(&self, _: &World) -> bool {
        true
    }
}

#[derive(Resource, Debug, Serialize, Deserialize)]
struct Last;

impl SimResource for Last {
    const NAME: &'static str = "zz.last";

    fn check(&self, _: &World) -> bool {
        true
    }
}

trait Register {
    fn register(registry: &mut StateRegistryBuilder);
}

impl<R: SimResource> Register for R {
    fn register(registry: &mut StateRegistryBuilder) {
        registry.register_resource::<R>();
    }
}

/// Whether a hash sink, fed `value`'s encoding in the gateway's batches, gives the hash of the
/// encoding's bytes in one piece, as `HashSink::of` takes them.
fn assert_hashed_as_encoded<T: Serialize>(value: &T) {
    let mut sink = HashSink::new();
    Binary::encode_to(value, &mut sink);
    assert_eq!(sink.finish(), HashSink::of(&Binary::encode(value)));
}

#[test]
fn a_hash_sink_takes_a_values_encoding_as_its_bytes() {
    // 12 `Num`s of 10 bytes each exceed a 64-byte batch, so a batch ends inside the value.
    let big = [Num::MIN; 12];
    assert!(Binary::encode(&big).len() > 64);
    assert_hashed_as_encoded(&big);
    assert_hashed_as_encoded(&(7_u8, Num::ONE, "name"));
    assert_hashed_as_encoded(&());
}

#[test]
#[should_panic(expected = "state type \"test.life\" registered twice")]
fn duplicate_names_are_refused() {
    let mut registry = types();
    registry.register_component::<Life>();
}

#[test]
#[should_panic(
    expected = "state type \"test.clock\" registered after its world's changes are tracked"
)]
fn a_type_registered_once_its_world_tracks_its_changes_is_refused() {
    // The tracking holds each type by its place, which a type registered later would move.
    let mut world = World::new();
    SimWorldBuilder::new(
        &mut world,
        SegmentSeed::ZERO,
        MatchRate::new(NonZeroU32::new(30).unwrap()),
    )
    .build();
    world.track(&mut StateDelta::default());
    SimWorldBuilder::reopen(&mut world)
        .fields()
        .registry
        .register_component::<Clock>();
}

#[test]
#[should_panic(expected = "restore needs a world without sim entities")]
fn restore_refuses_a_populated_world() {
    let mut world = plain_world();
    let _outcome = registry().restore(&snapshot(&plain_world()), &mut world);
}

/// A section of a delta that holds bytes: its type's name and its bytes.
type Section = (&'static str, Vec<u8>);

/// The sections of `delta` that hold bytes, by type name, in the registry's order.
fn sections(registry: &StateRegistry, delta: &StateDelta) -> Vec<Section> {
    (0..delta.sections())
        .filter(|&at| !delta.section(at).is_empty())
        .map(|at| (registry.entries[at].name, delta.section(at).to_vec()))
        .collect()
}

/// A world's state and a copy of it that follows by deltas.
#[derive(Debug)]
struct Following {
    registry: StateRegistry,
    world: World,
    copy: World,
    delta: StateDelta,
}

impl Following {
    fn new(registry: StateRegistry, world: World) -> Self {
        let mut following = Self {
            registry,
            world,
            copy: World::new(),
            delta: StateDelta::default(),
        };
        following.copy.init_resource::<EntityIndex>();
        following
            .registry
            .track(&mut following.world, &mut following.delta);
        following
            .registry
            .apply(&following.delta, &mut following.copy);
        following
    }

    /// Changes the world by `change`, copies what changed, and checks that the copy's state is
    /// the world's; the delta's lost and gained ids, and its sections that hold bytes.
    fn step(
        &mut self,
        change: impl FnOnce(&mut World),
    ) -> (Vec<StableId>, Vec<StableId>, Vec<Section>) {
        change(&mut self.world);
        self.registry.changes(&mut self.world, &mut self.delta);
        self.registry.apply(&self.delta, &mut self.copy);
        assert_eq!(self.by_type(&self.copy), self.by_type(&self.world));
        (
            self.delta.lost.clone(),
            self.delta.gained.clone(),
            sections(&self.registry, &self.delta),
        )
    }

    fn by_type(&self, world: &World) -> Vec<TypeHash> {
        let mut per_type = Vec::new();
        self.registry.hash_by_type(world, &mut per_type);
        per_type
    }
}

fn entity(world: &World, id: StableId) -> Entity {
    world.entity_of(id).unwrap()
}

#[test]
fn a_copy_follows_each_kind_of_change_by_the_values_that_changed() {
    // A world whose queries skip the unpredicted, as a predicting client's do.
    let mut world = plain_world();
    Unpredicted::register(&mut world);
    let mut following = Following::new(registry(), world);
    let (first, second) = (StableId::new(0), StableId::new(1));
    assert_eq!(by_type(&following.copy), by_type(&following.world));
    // No tick resource: each delta holds its absence, `None`, a 0 byte.
    let absent = ("sim.tick", vec![0]);
    let allocator = |world: &World| {
        (
            "sim.id_allocator",
            encoded(&[Some(world.resource::<IdAllocator>())]),
        )
    };

    // Nothing changed: nothing but the absent tick.
    assert_eq!(
        following.step(|_| {}),
        (vec![], vec![], vec![absent.clone()])
    );

    // One value changed: that value alone.
    let changed = following.step(|world| {
        world.get_mut::<Life>(entity(world, first)).unwrap().0 = Num::from_int(11).unwrap();
    });
    let health_11 = ("test.life", encoded(&[(first, Some(life(11)))]));
    assert_eq!(changed, (vec![], vec![], vec![absent.clone(), health_11]));

    // A new entity: its id, the allocator, and each of its values.
    let third = StableId::new(2);
    let spawned = following.step(|world| {
        let id = allocate(world);
        world.spawn((id, life(30)));
    });
    let health_30 = ("test.life", encoded(&[(third, Some(life(30)))]));
    assert_eq!(
        spawned,
        (
            vec![],
            vec![third],
            vec![allocator(&following.world), absent.clone(), health_30]
        )
    );

    // A removed component, and a despawned entity: its id alone, as its removals go with it.
    let removed = following.step(|world| {
        world.entity_mut(entity(world, first)).remove::<Position>();
        world.despawn(entity(world, second));
    });
    let unplaced = ("test.position", encoded(&[(first, None::<Position>)]));
    assert_eq!(
        removed,
        (vec![second], vec![], vec![absent.clone(), unplaced])
    );

    // An entity spawned and despawned between two copies, and a component removed and put back:
    // the allocator, and the value put back.
    let back = following.step(|world| {
        let id = allocate(world);
        let gone = world.spawn((id, life(40))).id();
        world.despawn(gone);
        let third = entity(world, third);
        world.entity_mut(third).remove::<Life>();
        world.entity_mut(third).insert(life(31));
    });
    let health_31 = ("test.life", encoded(&[(third, Some(life(31)))]));
    assert_eq!(
        back,
        (
            vec![],
            vec![],
            vec![allocator(&following.world), absent.clone(), health_31]
        )
    );

    // An entity given another stable id: the old id lost, the new one gained with every value.
    let fifth = StableId::new(4);
    let renamed = following.step(|world| {
        let id = allocate(world);
        world.entity_mut(entity(world, third)).insert(id);
    });
    let moved = ("test.life", encoded(&[(fifth, Some(life(31)))]));
    assert_eq!(
        renamed,
        (
            vec![third],
            vec![fifth],
            vec![allocator(&following.world), absent.clone(), moved]
        )
    );

    // A value of an entity the world's default filters hide, as a client hides the units it
    // does not predict: copied all the same.
    let hidden = following.step(|world| {
        let fifth = entity(world, fifth);
        world.entity_mut(fifth).insert(Unpredicted);
        world.get_mut::<Life>(fifth).unwrap().0 = Num::from_int(32).unwrap();
    });
    let health_32 = ("test.life", encoded(&[(fifth, Some(life(32)))]));
    assert_eq!(hidden, (vec![], vec![], vec![absent.clone(), health_32]));
    // A lookup by id finds it, one that honors the filters does not; a plain entity both find,
    // and a despawned one neither.
    let world = &following.world;
    assert!(world.entity_of(fifth).is_some());
    assert_eq!(world.queried_entity_of(fifth), None);
    assert_eq!(world.queried_entity_of(first), Some(entity(world, first)));
    assert_eq!(world.entity_of(second), None);
    assert_eq!(world.queried_entity_of(second), None);
    // A value of an entity out of the world, as a rider is, Bevy's `Disabled` hiding it from
    // every query that does not name it: copied all the same.
    let ridden = following.step(|world| {
        let first = entity(world, first);
        world.entity_mut(first).insert(Disabled);
        world.get_mut::<Life>(first).unwrap().0 = Num::from_int(12).unwrap();
    });
    let health_12 = ("test.life", encoded(&[(first, Some(life(12)))]));
    assert_eq!(ridden, (vec![], vec![], vec![absent.clone(), health_12]));
    // A value removed from it, and from one the filters hide: each removal copied all the same.
    let left = following.step(|world| {
        for id in [first, fifth] {
            let unit = entity(world, id);
            world.entity_mut(unit).remove::<Life>();
        }
    });
    let lives_gone = (
        "test.life",
        encoded(&[(first, None::<Life>), (fifth, None)]),
    );
    assert_eq!(left, (vec![], vec![], vec![absent.clone(), lives_gone]));

    // A resource inserted, then removed.
    let tick = SimTick::new(Tick::new(5));
    let inserted = following.step(|world| world.insert_resource(tick));
    let present = ("sim.tick", encoded(&[Some(tick)]));
    assert_eq!(inserted, (vec![], vec![], vec![present]));
    let gone = following.step(|world| {
        world.remove_resource::<SimTick>();
    });
    assert_eq!(gone, (vec![], vec![], vec![absent]));
}

#[test]
fn a_copy_takes_every_value_after_a_tick_check_finds_the_last_copy_too_old() {
    let mut following = Following::new(registry(), plain_world());
    let (first, second) = (StableId::new(0), StableId::new(1));
    let absent = ("sim.tick", vec![0]);

    // Bevy's check of the change ticks, at `present`, finds the last copy within the maximum
    // change age: it keeps its tick, and the next copy takes nothing new.
    let present = following.world.change_tick();
    following
        .world
        .resource_mut::<StateChanges>()
        .check_ticks(present);
    assert_eq!(
        following.step(|_| {}),
        (vec![], vec![], vec![absent.clone()])
    );

    // The check finds the last copy one tick older than the maximum age. The first's life
    // changed after it, but as long ago as that age, to which the check clamps the change's tick,
    // so it reads as no newer than the copy; the second's changed a tick ago. The next copy takes
    // every value, as a first does: the allocator and the first's position, which did not
    // change, among them.
    let present = following.world.change_tick();
    let ago = |ticks: u32| ChangeTick::new(present.get().wrapping_sub(ticks));
    let max_age = ChangeTick::MAX.get();
    let world = &mut following.world;
    let mut long_ago = world.get_mut::<Life>(entity(world, first)).unwrap();
    *long_ago = life(11);
    long_ago.set_last_changed(ago(max_age));
    *world.get_mut::<Life>(entity(world, second)).unwrap() = life(21);
    let mut recorded = world.resource_mut::<StateChanges>();
    recorded.set_since(ago(max_age + 1));
    recorded.check_ticks(present);
    let (_, _, sections) = following.step(|_| {});
    let allocator = encoded(&[Some(following.world.resource::<IdAllocator>())]);
    let healths = encoded(&[(first, Some(life(11))), (second, Some(life(21)))]);
    assert_eq!(
        sections,
        [
            ("sim.id_allocator", allocator),
            absent,
            ("test.life", healths),
            ("test.position", encoded(&[(first, Some(position(1)))])),
        ]
    );
}

/// Stands for a state component that requires another, as a unit's modifiers require their
/// clocks.
#[derive(Component, Debug, Clone, Copy, Serialize, Deserialize)]
#[require(Clock)]
struct Timed(u32);

#[derive(Component, Debug, Clone, Copy, Default, Serialize, Deserialize)]
struct Clock(u32);

impl SimComponent for Timed {
    const NAME: &'static str = "test.timed";
    type Host = OnAny;

    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl SimComponent for Clock {
    const NAME: &'static str = "test.clock";
    type Host = OnAny;

    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

#[test]
fn a_copy_keeps_a_required_component_removed_before_its_requirer_changes() {
    let mut registry = StateRegistry::builder();
    registry.register_component::<Timed>();
    registry.register_component::<Clock>();
    let mut world = new_world();
    let id = allocate(&mut world);
    world.spawn((id, Timed(1)));
    let mut following = Following::new(registry.build(), world);
    following.step(|world| {
        world.entity_mut(entity(world, id)).remove::<Clock>();
    });
    // The changed value alone: no removal of the clock, which an insert would have put back.
    let (_, _, sections) = following.step(|world| {
        world.get_mut::<Timed>(entity(world, id)).unwrap().0 = 2;
    });
    let timed = ("test.timed", encoded(&[(id, Some(Timed(2)))]));
    assert_eq!(sections, [("sim.tick", vec![0]), timed]);
    assert!(
        following
            .copy
            .get::<Clock>(entity(&following.copy, id))
            .is_none()
    );
}

/// A state type of the name `test.layout` that holds a `T`.
#[derive(Component, Debug, Serialize, Deserialize)]
struct Held<T: Send + Sync + 'static>(T);

impl<T: Serialize + DeserializeOwned + Send + Sync + 'static> SimComponent for Held<T> {
    const NAME: &'static str = "test.layout";
    type Host = OnAny;

    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

/// A `u32` under another type, with the same layout.
#[derive(Debug, Serialize, Deserialize)]
struct Again(u32);

#[derive(Debug, Serialize, Deserialize)]
struct Point {
    x: u32,
    y: u32,
}

/// `Point` with its fields in the other order.
#[derive(Debug, Serialize, Deserialize)]
struct Turned {
    y: u32,
    x: u32,
}

#[derive(Debug, Serialize, Deserialize)]
enum Pick {
    First(u32),
    Second,
}

/// `Pick` with its variants in the other order.
#[derive(Debug, Serialize, Deserialize)]
enum Swapped {
    Second,
    First(u32),
}

/// A type whose decode reads a `T`, then refuses it, as a decode whose checks refuse every draw
/// does.
#[derive(Debug, Serialize)]
struct Refused<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Refused<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        T::deserialize(deserializer)?;
        Err(D::Error::custom("refused"))
    }
}

#[test]
fn a_types_layout_fingerprint_moves_with_its_encoding_alone() {
    // Each registry holds `sim`'s own types and one `test.layout`. A field more, fields or
    // variants in another order, and a wider number in a decode that refuses every draw, each
    // move its fingerprint; the same layout under another type keeps it, and the others keep
    // theirs.
    let layout = |register: fn(&mut StateRegistryBuilder)| {
        let mut registry = StateRegistry::builder();
        register(&mut registry);
        registry.build().layout()
    };
    let of = |layout: &[(&'static str, StateHash)], name| {
        layout
            .iter()
            .find(|&&(held, _)| held == name)
            .map(|&(_, fingerprint)| fingerprint)
            .unwrap()
    };
    let narrow = layout(StateRegistryBuilder::register_component::<Held<u32>>);
    let again = layout(StateRegistryBuilder::register_component::<Held<Again>>);
    assert_eq!(of(&narrow, "test.layout"), of(&again, "test.layout"));
    let changes = [
        (
            narrow,
            layout(StateRegistryBuilder::register_component::<Held<(u32, bool)>>),
        ),
        (
            layout(StateRegistryBuilder::register_component::<Held<Point>>),
            layout(StateRegistryBuilder::register_component::<Held<Turned>>),
        ),
        (
            layout(StateRegistryBuilder::register_component::<Held<Pick>>),
            layout(StateRegistryBuilder::register_component::<Held<Swapped>>),
        ),
        (
            layout(StateRegistryBuilder::register_component::<Held<Refused<u32>>>),
            layout(StateRegistryBuilder::register_component::<Held<Refused<u64>>>),
        ),
    ];
    for (at, (before, after)) in changes.iter().enumerate() {
        assert_ne!(of(before, "test.layout"), of(after, "test.layout"), "{at}");
        for name in [
            "sim.entities",
            "sim.id_allocator",
            "sim.position",
            "sim.tick",
        ] {
            assert_eq!(of(before, name), of(after, name), "{at}: {name}");
        }
    }
}

/// A unit a predicting client starts to predict counts each of its state parts changed, so a pass
/// that follows changes takes it, though its parts kept the ticks they had while hidden; a part
/// that is no state, and a unit not started, stay as they were.
#[test]
fn a_unit_predicted_again_counts_its_state_changed() {
    let mut world = new_world();
    world.insert_resource(registry());
    world.add_observer(StateRegistry::predicted);
    let [started, other] = [0, 1].map(|x| {
        let id = allocate(&mut world);
        world.spawn((id, position(x), life(10), Replicated)).id()
    });
    // A pass ran past the spawns: nothing changed since.
    let ran = world.change_tick();
    world.increment_change_tick();
    let changed = |world: &World, entity: Entity| {
        let unit = world.entity(entity);
        let now = world.read_change_tick();
        [
            unit.get_change_ticks::<Position>(),
            unit.get_change_ticks::<Life>(),
            unit.get_change_ticks::<Replicated>(),
        ]
        .map(|ticks| ticks.unwrap().is_changed(ran, now))
    };
    assert_eq!(changed(&world, started), [false; 3]);
    world.trigger(PredictionStarted { entity: started });
    world.flush();
    assert_eq!(changed(&world, started), [true, true, false]);
    assert_eq!(changed(&world, other), [false; 3]);
}
