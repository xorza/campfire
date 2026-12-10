use std::collections::VecDeque;

use bevy_ecs::world::World;
use campfire_codec::Decoded;
use campfire_common::{DomainHasher, StateHash};

use crate::host_rule::HostRule;
use crate::id_allocator::IdAllocator;
use crate::restoring::Restoring;
use crate::sim_state::{SimComponent, SimResource};
use crate::stable_id::StableId;
use crate::stable_id::entity_index::EntityIndex;
use crate::state_registry::breach::Breach;
use crate::state_registry::decoded_state::DecodedState;
use crate::state_registry::error::SnapshotError;
use crate::state_registry::hash_sink::HashSink;
use crate::state_registry::{
    BODY_LEN_BYTES, ForeignCheck, HASH_DOMAIN, IndexWalk, NAME_LEN_BYTES, SNAPSHOT_TAG,
    StateRegistry, VERSION_BYTES, fold, take,
};
use crate::state_rewritten::StateRewritten;

/// How a restore decodes a type's section: the entities' ids, a resource it inserts at once, or
/// a component's values it keeps for the write of each entity.
#[derive(Debug, Clone, Copy)]
pub(super) enum Decode {
    Entities,
    Resource(fn(&mut World, &[u8]) -> Result<(), SnapshotError>),
    Component(fn(&mut World, &[u8], &mut DecodedState) -> Result<(), SnapshotError>),
}

/// One type's part of a snapshot, and the bytes after it.
#[derive(Debug)]
pub(super) struct SnapshotSection<'a> {
    pub(super) name: &'a [u8],
    pub(super) body: &'a [u8],
    pub(super) rest: &'a [u8],
}

/// Bytes split off the front, and the bytes after them.
#[derive(Debug)]
struct Split<'a> {
    head: &'a [u8],
    rest: &'a [u8],
}

impl StateRegistry {
    /// Restores `snapshot` into `world`, which must hold no sim entities, and gives the restored
    /// state's hash, `hash`'s, from the snapshot's own bodies; refuses bytes that are not the
    /// canonical encoding of what they restore, or a value that breaks its type's rules, each
    /// type checked once all are decoded. Every state holds each resource, so one the snapshot
    /// records as absent is refused. On an error the world is left partly restored and should be
    /// discarded.
    pub fn restore(&self, snapshot: &[u8], world: &mut World) -> Result<StateHash, SnapshotError> {
        assert!(
            world
                .get_resource::<EntityIndex>()
                .is_none_or(|index| index.iter().next().is_none()),
            "restore needs a world without sim entities"
        );
        world.init_resource::<EntityIndex>();

        let rest = snapshot
            .strip_prefix(SNAPSHOT_TAG)
            .ok_or(SnapshotError::NotSnapshot)?;
        let (version, mut rest) = rest
            .split_first_chunk::<VERSION_BYTES>()
            .ok_or(SnapshotError::Truncated)?;
        let version = u32::from_le_bytes(*version);
        if version != Self::DATA_VERSION {
            return Err(SnapshotError::OtherVersion {
                found: version,
                read: Self::DATA_VERSION,
            });
        }
        let mut bodies = Vec::with_capacity(self.entries.len());
        for entry in &self.entries {
            // A snapshot that ends where the registry expects a type lacks that type.
            if rest.is_empty() {
                return Err(SnapshotError::TypesDiffer);
            }
            let section = read_section(rest)?;
            if section.name != entry.name.as_bytes() {
                return Err(SnapshotError::TypesDiffer);
            }
            bodies.push(section.body);
            rest = section.rest;
        }
        if !rest.is_empty() {
            // A whole section after the last type is a type the registry lacks.
            return Err(if read_section(rest).is_ok() {
                SnapshotError::TypesDiffer
            } else {
                SnapshotError::Trailing
            });
        }

        world.insert_resource(Restoring);
        let restored = self.put_in(world, &bodies);
        world.remove_resource::<Restoring>();
        restored?;
        // The caches that follow the state's changes build again from the restored state.
        world.trigger(StateRewritten);
        // Postcard accepts some encodings that are not its own, such as an overlong varint, so
        // only a second encoding shows that no other bytes restore to this state: each type's
        // again, in one buffer of the largest, against its body in place. The bodies, then the
        // state's, hash as a snapshot's do.
        let mut total = DomainHasher::new(HASH_DOMAIN);
        let mut canonical = Vec::new();
        let walk = IndexWalk::of(world);
        for (entry, body) in self.entries.iter().zip(&bodies) {
            canonical.clear();
            (entry.encode)(world, &walk, &mut canonical);
            if canonical != *body {
                return Err(SnapshotError::NotCanonical);
            }
            fold(&mut total, entry.name, &HashSink::of(body));
        }
        Ok(total.finish())
    }

    /// Puts each type's section of `bodies` in `world`, and checks the state: each resource as
    /// it decodes, then each entity once, with every value of it, once every section is decoded
    /// (02-engine-core.md, A restore writes each entity once).
    fn put_in(&self, world: &mut World, bodies: &[&[u8]]) -> Result<(), SnapshotError> {
        let mut decoded = DecodedState::default();
        for (entry, body) in self.entries.iter().zip(bodies) {
            match entry.decode {
                Decode::Entities => decoded.entities(decode_entities(body)?),
                Decode::Resource(decode) => decode(world, body)?,
                Decode::Component(decode) => decode(world, body, &mut decoded)?,
            }
        }
        decoded.write(world)?;

        let last_id = world.resource::<EntityIndex>().last_allocated();
        if let Some(last_id) = last_id
            && !world
                .get_resource::<IdAllocator>()
                .is_some_and(|allocator| allocator.is_issued(last_id))
        {
            return Err(SnapshotError::AllocatorBehind);
        }
        self.check(world)
    }

    /// Checks the state of `world` as a restore checks it: each type's own rules, then the rules
    /// of it that other modules know, with its host among them.
    pub fn check(&self, world: &World) -> Result<(), SnapshotError> {
        for entry in &self.entries {
            (entry.check)(world)?;
        }
        for foreign in &self.foreign {
            match *foreign {
                ForeignCheck::Rule { name, check } => {
                    check(world).map_err(|breach| SnapshotError::Invalid {
                        ty: name,
                        id: match breach {
                            Breach::Entity(entity) => Some(
                                *world
                                    .get::<StableId>(entity)
                                    .expect("a breach names an entity of the match"),
                            ),
                            Breach::Match => None,
                        },
                    })?;
                }
                ForeignCheck::Shape(check) => check(world)?,
            }
        }
        Ok(())
    }
}

pub(super) fn read_section(bytes: &[u8]) -> Result<SnapshotSection<'_>, SnapshotError> {
    let (name_len, rest) = bytes
        .split_at_checked(NAME_LEN_BYTES)
        .ok_or(SnapshotError::Truncated)?;
    let name = split_len(
        rest,
        u32::from_le_bytes(name_len.try_into().expect("u32 bytes")).into(),
    )?;
    let (body_len, rest) = name
        .rest
        .split_at_checked(BODY_LEN_BYTES)
        .ok_or(SnapshotError::Truncated)?;
    let body = split_len(
        rest,
        u64::from_le_bytes(body_len.try_into().expect("u64 bytes")),
    )?;
    Ok(SnapshotSection {
        name: name.head,
        body: body.head,
        rest: body.rest,
    })
}

/// Splits off `len` bytes; a length beyond memory cannot be present, so it is a truncation too.
fn split_len(bytes: &[u8], len: u64) -> Result<Split<'_>, SnapshotError> {
    let (head, rest) = usize::try_from(len)
        .ok()
        .and_then(|len| bytes.split_at_checked(len))
        .ok_or(SnapshotError::Truncated)?;
    Ok(Split { head, rest })
}

/// The entities' stable ids, in order.
fn decode_entities(mut body: &[u8]) -> Result<Vec<StableId>, SnapshotError> {
    let mut ids: Vec<StableId> = Vec::new();
    while !body.is_empty() {
        let Decoded { value: id, rest } = take::<StableId>(body)?;
        if ids.last().is_some_and(|&previous| previous >= id) {
            return Err(SnapshotError::NotCanonical);
        }
        ids.push(id);
        body = rest;
    }
    Ok(ids)
}

/// Whether an archetype of `world` holds `C`: one that none does has no value to check, with no
/// walk of the entities.
fn is_held<C: SimComponent>(world: &World) -> bool {
    world.components().component_id::<C>().is_some_and(|id| {
        world
            .archetypes()
            .iter()
            .any(|archetype| !archetype.is_empty() && archetype.contains(id))
    })
}

/// The values of `C`, each by its entity's id, in order, into `decoded`.
pub(super) fn decode_component<C: SimComponent>(
    world: &mut World,
    mut body: &[u8],
    decoded: &mut DecodedState,
) -> Result<(), SnapshotError> {
    let mut values: VecDeque<(StableId, C)> = VecDeque::new();
    while !body.is_empty() {
        let Decoded {
            value: (id, component),
            rest,
        } = take::<(StableId, C)>(body)?;
        if values.back().is_some_and(|&(previous, _)| previous >= id) {
            return Err(SnapshotError::NotCanonical);
        }
        values.push_back((id, component));
        body = rest;
    }
    decoded.component(world, values);
    Ok(())
}

pub(super) fn decode_resource<R: SimResource>(
    world: &mut World,
    body: &[u8],
) -> Result<(), SnapshotError> {
    let Decoded { value, rest } = take::<Option<R>>(body)?;
    if !rest.is_empty() {
        return Err(SnapshotError::Trailing);
    }
    world.insert_resource(value.ok_or(SnapshotError::Missing(R::NAME))?);
    Ok(())
}

pub(super) fn check_component<C: SimComponent>(world: &World) -> Result<(), SnapshotError> {
    if !is_held::<C>(world) {
        return Ok(());
    }
    for (id, entity) in world.resource::<EntityIndex>().iter() {
        let Some(component) = world.get::<C>(entity) else {
            continue;
        };
        if !C::Host::holds(world, entity) {
            return Err(SnapshotError::WrongHost { ty: C::NAME, id });
        }
        if !component.check(world, entity) {
            return Err(SnapshotError::Invalid {
                ty: C::NAME,
                id: Some(id),
            });
        }
    }
    Ok(())
}

/// Whether every entity that holds `C` is of `H`; the error that names the first that is not.
pub(super) fn holders_hosted<C: SimComponent, H: HostRule>(
    world: &World,
) -> Result<(), SnapshotError> {
    let index = world.resource::<EntityIndex>();
    match index
        .iter()
        .find(|&(_, entity)| world.get::<C>(entity).is_some() && !H::holds(world, entity))
    {
        Some((id, _)) => Err(SnapshotError::WrongHost { ty: C::NAME, id }),
        None => Ok(()),
    }
}

/// Whether every entity that holds `H` holds `C`; the error that names the first that does not.
pub(super) fn holders_hold<H: SimComponent, C: SimComponent>(
    world: &World,
) -> Result<(), SnapshotError> {
    let index = world.resource::<EntityIndex>();
    let lacks = index.iter().find(|&(_, entity)| {
        let held = world.entity(entity);
        held.contains::<H>() && !held.contains::<C>()
    });
    match lacks {
        Some((id, _)) => Err(SnapshotError::Lacks {
            holder: H::NAME,
            needs: C::NAME,
            id,
        }),
        None => Ok(()),
    }
}

pub(super) fn check_resource<R: SimResource>(world: &World) -> Result<(), SnapshotError> {
    if world
        .get_resource::<R>()
        .is_none_or(|resource| resource.check(world))
    {
        Ok(())
    } else {
        Err(SnapshotError::Invalid {
            ty: R::NAME,
            id: None,
        })
    }
}
