use std::any::Any;
use std::fmt;

use bevy_ecs::entity::Entity;
use bevy_ecs::resource::Resource;
use bevy_ecs::world::{EntityRef, World};
use campfire_codec::{Binary, BinaryError, Decoded, Sink};
use campfire_common::{DomainHasher, HashDomain, Meaning, StateHash, Value32};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::sim_state::{SimComponent, SimResource};
use crate::stable_id::StableId;
use crate::stable_id::entity_index::EntityIndex;
use crate::state_registry::breach::Breach;
use crate::state_registry::delta::{
    ApplyPass, Copying, apply_component, apply_resource, copy_component, copy_query, copy_resource,
    mark_component, watch_component,
};
use crate::state_registry::error::SnapshotError;
use crate::state_registry::hash_sink::HashSink;
use crate::state_registry::restore::{
    Decode, check_component, check_resource, decode_component, decode_resource,
};
use crate::state_registry::state_registry_builder::StateRegistryBuilder;

#[cfg(feature = "internals")]
pub(crate) mod bench;
pub(crate) mod breach;
pub(crate) mod copy_queries;
mod decoded_state;
mod delta;
pub(crate) mod error;
mod hash_sink;
mod restore;
pub(crate) mod state_delta;
pub(crate) mod state_registry_builder;

/// Starts the combined hash, so no other BLAKE3 use can produce the same state hash.
const HASH_DOMAIN: HashDomain<StateHash> = HashDomain::new("campfire/state/v1");
/// The domain of `StateRegistry::digest`.
const DIGEST_DOMAIN: HashDomain<StateHash> = HashDomain::new("campfire/digest/v1");
/// Starts every snapshot, so other bytes are refused at once.
const SNAPSHOT_TAG: &[u8] = b"campfire/snapshot/v1";
/// The built-in type listing every live stable id, so an entity with no registered component
/// still survives a snapshot.
const ENTITIES: &str = "sim.entities";
const VERSION_BYTES: usize = size_of::<u32>();
const NAME_LEN_BYTES: usize = size_of::<u32>();
const BODY_LEN_BYTES: usize = size_of::<u64>();

/// The types that make up the simulated state, and what is done with them: hash, snapshot,
/// restore, and copy what changed to another world. Each type walks entities in stable-id order,
/// and a snapshot's section for a type holds exactly the bytes its hash consumes, so a snapshot
/// and its hash cannot disagree. Its types are fixed, as its `StateRegistryBuilder` built it: a
/// record of a world's changes holds each type by its place among them.
#[derive(Resource, Debug, Clone)]
pub struct StateRegistry {
    entries: Vec<Entry>,
    foreign: Vec<ForeignCheck>,
}

/// A rule of a registered state type that a capability other than its owner knows, checked as
/// the type's own check is: a rule of the type `name`, or a part or a kind its holders need,
/// which names its own error.
#[derive(Debug, Clone)]
enum ForeignCheck {
    Rule {
        name: &'static str,
        check: fn(&World) -> Result<(), Breach>,
    },
    Shape(fn(&World) -> Result<(), SnapshotError>),
}

#[derive(Debug, Clone)]
struct Entry {
    name: &'static str,
    /// Writes the type's section of a world, whose walk it is given.
    encode: fn(&World, &IndexWalk<'_>, &mut dyn Sink),
    decode: Decode,
    /// Whether every value of the type keeps its rules, once everything is decoded; the error
    /// that names the first that breaks them.
    check: fn(&World) -> Result<(), SnapshotError>,
    /// Writes the type's section of a `StateDelta`, through the query `copy_query` made.
    copy: fn(&mut World, &Copying<'_>, Option<&mut CopyQuery>, &mut Vec<u8>),
    /// Makes the query a component type copies its values through, once, as a world starts
    /// recording its changes; none for a resource or the entity list.
    copy_query: Option<fn(&mut World) -> Box<CopyQuery>>,
    /// Applies the type's section of a `StateDelta`, in one of its two passes.
    apply: fn(&mut World, &[u8], ApplyPass),
    /// Records each removal of the type's component, at its place in the registry, in the
    /// world's `StateChanges`.
    watch: fn(&mut World, u16),
    /// Marks the type's component of an entity changed, when it holds one.
    mark: fn(&mut World, Entity),
    #[cfg(feature = "internals")]
    scramble: fn(&mut internals::Draws, &mut World) -> bool,
    /// Changes where a value of the type sits, as a mutation says.
    #[cfg(feature = "internals")]
    mutate: fn(&mut internals::Draws, &mut World, internals::Mutation) -> bool,
    /// Writes into the buffer the encodings of values of the type the draws make: what its
    /// layout fingerprint digests.
    #[cfg(feature = "internals")]
    layout: fn(&mut internals::Draws, &mut Vec<u8>),
}

impl Entry {
    /// The entry of the built-in list of every live stable id.
    fn entities() -> Self {
        Self {
            name: ENTITIES,
            encode: encode_entities,
            decode: Decode::Entities,
            check: |_| Ok(()),
            copy: |_, _, _, _| {},
            copy_query: None,
            apply: |_, _, _| {},
            watch: |_, _| {},
            mark: |_, _| {},
            #[cfg(feature = "internals")]
            scramble: internals::Draws::scramble_entities,
            #[cfg(feature = "internals")]
            mutate: |_, _, _| false,
            #[cfg(feature = "internals")]
            layout: |_, _| {},
        }
    }

    /// The entry of the component type `C`.
    fn component<C: SimComponent>() -> Self {
        Self {
            name: C::NAME,
            encode: encode_component::<C>,
            decode: Decode::Component(decode_component::<C>),
            check: check_component::<C>,
            copy: copy_component::<C>,
            copy_query: Some(copy_query::<C>),
            apply: apply_component::<C>,
            watch: watch_component::<C>,
            mark: mark_component::<C>,
            #[cfg(feature = "internals")]
            scramble: internals::Draws::scramble_component::<C>,
            #[cfg(feature = "internals")]
            mutate: internals::Draws::mutate_component::<C>,
            #[cfg(feature = "internals")]
            layout: internals::Draws::layout_of::<C>,
        }
    }

    /// The entry of the resource type `R`.
    fn resource<R: SimResource>() -> Self {
        Self {
            name: R::NAME,
            encode: encode_resource::<R>,
            decode: Decode::Resource(decode_resource::<R>),
            check: check_resource::<R>,
            copy: copy_resource::<R>,
            copy_query: None,
            apply: apply_resource::<R>,
            watch: |_, _| {},
            mark: |_, _| {},
            #[cfg(feature = "internals")]
            scramble: internals::Draws::scramble_resource::<R>,
            #[cfg(feature = "internals")]
            mutate: internals::Draws::mutate_resource::<R>,
            #[cfg(feature = "internals")]
            layout: internals::Draws::layout_of::<R>,
        }
    }
}

/// A type's copy query, as a world's `CopyQueries` holds it.
type CopyQuery = dyn Any + Send + Sync;

/// The hash of one registered type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TypeHash {
    pub name: &'static str,
    pub hash: StateTypeHash,
}

/// The hash of one state type's encoding in its own domain, a part the state hash folds after the
/// type's name under the state's domain.
pub type StateTypeHash = Value32<StateTypeHashMeaning>;

/// The meaning of a `StateTypeHash`.
#[derive(Debug)]
pub enum StateTypeHashMeaning {}

impl Meaning for StateTypeHashMeaning {
    const NAME: &'static str = "StateTypeHash";
}

impl StateRegistry {
    /// The most bytes a snapshot's file may hold to be read whole: a match's whole state, a few
    /// mebibytes for the test modes' units, so a gibibyte is far past one and refuses a file
    /// of another kind before a restore or a verifier holds it in memory.
    pub const MAX_SNAPSHOT_LEN: usize = 1 << 30;

    /// The data version of the snapshots this release writes and reads, raised whenever a release
    /// changes their format, a type's layout included, as Minecraft's `DataVersion` is: a snapshot
    /// of another is refused, naming both, and the converter from the version before, which saves
    /// plan (02-engine-core.md, One-way converters), comes with the first release that raises it.
    pub const DATA_VERSION: u32 = 119;

    /// The builder of a registry with the sim's own state: the entity list, the id allocator,
    /// the tick and positions.
    pub fn builder() -> StateRegistryBuilder {
        StateRegistryBuilder::new()
    }

    /// Whether `C` is registered.
    pub fn holds<C: SimComponent>(&self) -> bool {
        self.entries
            .binary_search_by(|held| held.name.cmp(C::NAME))
            .is_ok()
    }

    /// The hash of `bytes` under a domain of its own: a digest of values that a test or a check
    /// derives from the state, which no state hash can equal.
    pub fn digest(bytes: &[u8]) -> StateHash {
        let mut hasher = DomainHasher::new(DIGEST_DOMAIN);
        hasher.update(bytes);
        hasher.finish()
    }

    pub fn hash(&self, world: &World) -> StateHash {
        self.combine(world, None)
    }

    /// The state hash, and each type's hash into `per_type`, which is cleared first.
    pub fn hash_by_type(&self, world: &World, per_type: &mut Vec<TypeHash>) -> StateHash {
        per_type.clear();
        per_type.reserve_exact(self.entries.len());
        self.combine(world, Some(per_type))
    }

    /// Writes the snapshot of `world` into `out`, which is cleared first: the tag, the `u32` data
    /// version, then for each type in name order a `u32` name length, the name, a `u64` body
    /// length and the body, all little-endian. Its state hash, `hash`'s, from the bodies it
    /// wrote, so a checkpoint encodes its state once.
    pub fn snapshot(&self, world: &World, out: &mut Vec<u8>) -> StateHash {
        out.clear();
        out.extend_from_slice(SNAPSHOT_TAG);
        out.extend_from_slice(&Self::DATA_VERSION.to_le_bytes());
        let mut total = DomainHasher::new(HASH_DOMAIN);
        let walk = IndexWalk::of(world);
        for entry in &self.entries {
            out.extend_from_slice(&name_len(entry.name).to_le_bytes());
            out.extend_from_slice(entry.name.as_bytes());
            let len_at = out.len();
            out.extend_from_slice(&[0; BODY_LEN_BYTES]);
            (entry.encode)(world, &walk, out);
            let body = &out[len_at + BODY_LEN_BYTES..];
            fold(&mut total, entry.name, &HashSink::of(body));
            let body_len = u64::try_from(body.len()).expect("snapshot above 2⁶⁴ bytes");
            out[len_at..len_at + BODY_LEN_BYTES].copy_from_slice(&body_len.to_le_bytes());
        }
        total.finish()
    }

    fn combine(&self, world: &World, mut per_type: Option<&mut Vec<TypeHash>>) -> StateHash {
        let mut total = DomainHasher::new(HASH_DOMAIN);
        let mut sink = HashSink::new();
        let walk = IndexWalk::of(world);
        for entry in &self.entries {
            (entry.encode)(world, &walk, &mut sink);
            let hash = sink.finish();
            fold(&mut total, entry.name, &hash);
            if let Some(per_type) = per_type.as_deref_mut() {
                per_type.push(TypeHash {
                    name: entry.name,
                    hash,
                });
            }
        }
        total.finish()
    }
}

impl Default for StateRegistry {
    fn default() -> Self {
        Self::builder().build()
    }
}

/// Adds the hash of the type `name` to a state hash's `total`.
fn fold(total: &mut DomainHasher<StateHash>, name: &str, hash: &StateTypeHash) {
    total
        .update(&name_len(name).to_le_bytes())
        .update(name.as_bytes())
        .update(hash.as_bytes());
}

fn name_len(name: &str) -> u32 {
    u32::try_from(name.len()).expect("state type name above 4 GiB")
}

/// Reads one value and the bytes after it.
fn take<T: DeserializeOwned + Serialize>(bytes: &[u8]) -> Result<Decoded<'_, T>, SnapshotError> {
    Binary::take(bytes).map_err(|error| match error {
        BinaryError::Truncated => SnapshotError::Truncated,
        BinaryError::NotCanonical => SnapshotError::NotCanonical,
        BinaryError::Malformed(malformed) => SnapshotError::Malformed(malformed),
    })
}

/// What a hash or a snapshot of a world gathers once for every component type's section: the
/// walk of the index and the scan of the archetypes, done for each type, cost more than the
/// values' encoding (02-engine-core.md, Each state type walks the entity index).
struct IndexWalk<'w> {
    /// Each entity of the index in stable-id order, with its reference, which found its
    /// archetype.
    entities: Vec<(StableId, EntityRef<'w>)>,
    /// By a component id's index, whether an entity holds the component.
    held: Vec<bool>,
}

// An `EntityRef` has no `Debug`: the walk shows its ids.
impl fmt::Debug for IndexWalk<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ids = self.entities.iter().map(|(id, _)| id);
        f.debug_struct("IndexWalk")
            .field("entities", &ids.collect::<Vec<_>>())
            .field("held", &self.held)
            .finish()
    }
}

impl<'w> IndexWalk<'w> {
    fn of(world: &'w World) -> Self {
        let index = world.resource::<EntityIndex>();
        let mut entities = Vec::with_capacity(index.len_max());
        entities.extend(
            (index.iter()).filter_map(|(id, entity)| Some((id, world.get_entity(entity).ok()?))),
        );
        let mut held = vec![false; world.components().len()];
        for archetype in world.archetypes().iter() {
            if !archetype.is_empty() {
                for component in archetype.components() {
                    held[component.index()] = true;
                }
            }
        }
        Self { entities, held }
    }

    /// Each entity that holds `C`, by its id, in order, with its value; none where no archetype
    /// holds one, with no walk of the entities.
    fn holders<C: SimComponent>(&self, world: &World) -> impl Iterator<Item = (StableId, &'w C)> {
        let component = world.components().component_id::<C>();
        let held = component.filter(|component| self.held[component.index()]);
        held.into_iter().flat_map(|component| {
            let holders = self.entities.iter();
            holders
                .filter(move |(_, entity)| entity.contains_id(component))
                .map(|(id, entity)| (*id, entity.get::<C>().expect("a holder's value")))
        })
    }
}

fn encode_entities(world: &World, _: &IndexWalk<'_>, sink: &mut dyn Sink) {
    let ids = world.resource::<EntityIndex>().iter().map(|(id, _)| id);
    Binary::encode_each_to(ids, sink);
}

fn encode_component<C: SimComponent>(world: &World, walk: &IndexWalk<'_>, sink: &mut dyn Sink) {
    Binary::encode_each_to(walk.holders::<C>(world), sink);
}

/// A missing resource encodes differently from an empty one: the value goes in as an `Option`.
fn encode_resource<R: SimResource>(world: &World, _: &IndexWalk<'_>, sink: &mut dyn Sink) {
    Binary::encode_to(&world.get_resource::<R>(), sink);
}

#[cfg(feature = "internals")]
pub(crate) mod internals;

#[cfg(test)]
mod tests;
