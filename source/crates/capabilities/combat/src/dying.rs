use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Changed, Has, QueryState, With, Without};
use bevy_ecs::system::{Commands, Local, Query, Res, ResMut};
use bevy_ecs::world::World;
use campfire_actions::{ActionProgress, ProgressIndexes};
use campfire_common::Ticks;
use campfire_declarations::ById;
use campfire_math::{Num, RngStream};
use campfire_sim::{
    DueIndex, DueUnit, Keyed, MatchRate, Ordered, Position, SimRng, SimTick, StableId,
};
use campfire_stats::UnitPools;
use campfire_units::{Avatar, Dead, Died, Life, Owner, SpawnPoint, Teleported};
use campfire_units::{DeathRecord, Deaths, Fallen, UnitsWorld};
use campfire_values::UnitTags;
use campfire_values::{DeathKind, TagSet};
use campfire_values::{Team, UnitType};

use crate::decay::Decay;
use crate::demise::{Demise, TakenWay};
use crate::in_second_life::InSecondLife;
use crate::kept::Kept;
use crate::on_death::{FellBy, OnDeath};
use crate::recent_attackers::RecentAttackers;
use crate::respawn::Respawn;

/// Units that die at zero life, the dead that despawn, and the dead whose respawn is due.
#[derive(Debug)]
pub struct Dying;

impl Dying {
    /// The stream a death draws its way and its keep on.
    const WAY_STREAM: RngStream = RngStream::new("combat.death_way");

    /// A unit at zero life dies: its attack target, and the action it ordered or has under way,
    /// end, so nothing it began goes on after a respawn, and the Mode stage learns of it; one no
    /// strike took there died with no killer, of the first kind; it takes a way of its type's
    /// death by its kind, its tags and its overkill, and one whose type keeps it or despawns it
    /// decays when its way's time ends, `SimTick::FRAME_MOST` ticks at the least, so a frame's
    /// send holds its death (04-capabilities/combat.md, A death takes a way of its type;
    /// 04-capabilities/combat.md, A death replicates before its unit goes). They die in
    /// stable-id order, which the record of deaths keeps for the hooks the mode runs and the
    /// deaths it carries to the next tick.
    pub(super) fn die(
        mut commands: Commands<'_, '_>,
        (mut deaths, type_deaths, tick, rate, rng): (
            ResMut<'_, Deaths>,
            Res<'_, ById<UnitType, OnDeath>>,
            Res<'_, SimTick>,
            Res<'_, MatchRate>,
            Res<'_, SimRng>,
        ),
        mut units: Query<
            '_,
            '_,
            (
                Entity,
                &StableId,
                &Life,
                Option<&mut ActionProgress>,
                Option<&Team>,
                Option<&Owner>,
                Has<Avatar>,
                Option<&UnitTags>,
                Option<&UnitType>,
            ),
            (Without<Dead>, Changed<Life>),
        >,
        mut order: Local<'_, Ordered>,
        mut indexes: ProgressIndexes<'_>,
    ) {
        deaths.index_killed();
        let dying = units
            .iter()
            .filter(|(_, _, life, ..)| life.is_empty())
            .map(|(entity, &id, ..)| Keyed { id, entity });
        for &Keyed { entity, id } in order.sort(dying) {
            let (_, _, _, progress, team, owner, avatar, tags, unit_type) =
                units.get_mut(entity).expect("a dying unit of the order");
            if let Some(mut progress) = progress {
                let dues = &mut indexes.of(id, entity);
                progress.set_attack_target(None, dues);
                progress.set_turret_target(None, dues);
                progress.end(dues);
            }
            let tags = tags.map_or(TagSet::NONE, |tags| tags.tags);
            let killing = deaths.killing(id);
            let by_itself = killing.is_some_and(|death| death.killer == Some(id));
            let killing = killing.map(|death| (death.kind, death.overkill));
            let (kind, overkill) = killing.unwrap_or((DeathKind::FIRST, Num::ZERO));
            if killing.is_none() {
                let fallen = Fallen {
                    id,
                    team: team.copied(),
                    owner: owner.map(|owner| owner.player_slot()),
                    avatar,
                    tags,
                };
                let record = DeathRecord {
                    fallen,
                    killer: None,
                    kind,
                    overkill,
                };
                deaths.push(record, []);
            }
            let fell = FellBy {
                kind,
                tags,
                overkill,
            };
            // A type the book lacks, as one of no `combat` section, stays.
            let death = unit_type.and_then(|&unit_type| type_deaths.get(unit_type));
            let death = death.unwrap_or(&OnDeath::Stay);
            let taken = death.take(fell, *rate, || rng.open(Self::WAY_STREAM, id));
            let way = taken.way.map(|way| TakenWay {
                id: way.id,
                middle: tick.start().after(way.middle),
            });
            let demise = Demise {
                kind,
                way,
                by_itself,
            };
            if let Some(ticks) = taken.kept {
                let at = tick.start().after(ticks);
                commands.entity(entity).insert((Dead, demise, Decay { at }));
            } else {
                commands.entity(entity).insert((Dead, demise));
            }
            commands.trigger(Died { id });
        }
    }

    /// Removes each dead unit whose decay is due, at the end of its tick, but one a later stage
    /// keeps, which waits a tick more; it visits only the units the index of the decays due
    /// holds, by tick, then stable id, in a buffer it keeps, and hands the tick's batch to the
    /// removal in that order.
    pub(super) fn decay(
        world: &mut World,
        dead: &mut QueryState<(&Decay, Has<Kept>), With<Dead>>,
        (mut due, mut gone): (Local<'_, Vec<DueUnit>>, Local<'_, Vec<Entity>>),
    ) {
        let now = world.resource::<SimTick>().start();
        due.clear();
        world
            .resource_mut::<DueIndex<Decay>>()
            .take_due(now, &mut due);
        gone.clear();
        for &DueUnit { id, entity } in &*due {
            let Ok((&Decay { at }, kept)) = dead.get(world, entity) else {
                continue;
            };
            if at > now {
                world.resource_mut::<DueIndex<Decay>>().push(at, id, entity);
            } else if kept {
                let next = now.after(Ticks::ONE);
                (world.resource_mut::<DueIndex<Decay>>()).push(next, id, entity);
            } else {
                gone.push(entity);
            }
        }
        world.remove_units(&gone);
    }

    /// Brings back each dead unit whose respawn is due, at its spawn point with full pools, on its
    /// first life: put there at once, as what homes on it learns. It visits only the units the
    /// index of the respawns due holds, by tick, then stable id, in a buffer it keeps.
    pub(super) fn respawn(
        tick: Res<'_, SimTick>,
        mut commands: Commands<'_, '_>,
        mut index: ResMut<'_, DueIndex<Respawn>>,
        mut dead: Query<'_, '_, (&Respawn, &SpawnPoint, UnitPools, &mut Position), With<Dead>>,
        mut due: Local<'_, Vec<DueUnit>>,
    ) {
        let now = tick.start();
        due.clear();
        index.take_due(now, &mut due);
        for &DueUnit { id, entity } in &*due {
            let Ok((respawn, spawn, mut pools, mut position)) = dead.get_mut(entity) else {
                continue;
            };
            if respawn.at > now {
                index.push(respawn.at, id, entity);
                continue;
            }
            pools.fill();
            *position = Position::from(spawn.get());
            commands
                .entity(entity)
                .remove::<(Dead, Demise, Respawn, Decay, InSecondLife)>();
            commands.trigger(Teleported { id });
        }
    }

    /// Takes off the record each attacker of a dead unit whose respawn is due, so it comes back
    /// with none: the units the index of the respawns due holds, before the respawn takes them.
    pub(super) fn forget_attackers(
        tick: Res<'_, SimTick>,
        index: Res<'_, DueIndex<Respawn>>,
        mut dead: Query<'_, '_, (&Respawn, &mut RecentAttackers), With<Dead>>,
        mut due: Local<'_, Vec<DueUnit>>,
    ) {
        let now = tick.start();
        due.clear();
        index.peek_due(now, &mut due);
        for &DueUnit { entity, .. } in &*due {
            if let Ok((respawn, mut attackers)) = dead.get_mut(entity)
                && respawn.at <= now
            {
                attackers.clear();
            }
        }
    }
}
