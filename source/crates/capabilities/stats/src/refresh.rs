use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::entity::Entity;
use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::query::{Added, Allow, Changed, Has, Or, With, Without};
use bevy_ecs::system::{Local, ParamSet, Query, Res, ResMut};
use campfire_math::{Num, Rounding};
use campfire_sim::{EntityIndex, MatchRate, Removals, StableId, Unpredicted};
use campfire_units::{AccelStep, Dead, Life, MoveStep, PoolId, StatusTags, TagEffect, TurnStep};
use campfire_values::{NameId, UnitTags, UnitType};

use crate::level::Level;
use crate::live_carriers::LiveCarriers;
use crate::modifiers::Modifiers;
use crate::param_book::ParamBook;
use crate::param_source::ParamSource;
use crate::pool_book::PoolBook;
use crate::pools::Pools;
use crate::refresh_scratch::{RefreshScratch, Refreshing};
use crate::stat_book::StatBook;
use crate::stat_books::StatBooks;
use crate::unit_pools::UnitPools;
use crate::unit_stats::UnitStats;

/// The derived parts of units: their stats from their modifiers and level, and their pools as
/// they regenerate.
#[derive(Debug)]
pub struct Refresh;

impl Refresh {
    /// Derives the stats and tags of every unit whose level, modifiers or type changed, that died
    /// or came back, as a client may receive its type after its level, that is new, or that carries
    /// a live change of a unit it refreshes, a chain of them whole, and sets what holds their
    /// effect: how far it walks a tick and its pools' maxima, a pool keeping the rule of stats.md.
    /// A modifier its tags' immunities suppress gives no tags and no stats. Each stat is computed
    /// for every refreshing unit in the stat book's order, so a live change reads its source's
    /// stats once they are final; a live change whose source is gone keeps the value it last had.
    /// An effect whose stat the mode does not declare keeps what the unit's type gave it as it
    /// spawned. A rider out of the world derives them too, as its container's modifier reaches it
    /// (04-capabilities/combat.md, A container's modifier holds on its riders). A predicting client
    /// derives the stats and tags of every unit it holds, as their inputs reach it, so an aura's
    /// numbers resolve there as on the server (10-replication-audiences.md, A client derives what
    /// it can for every unit it holds); it writes nothing else of a unit it holds as the server
    /// sent it.
    #[expect(
        clippy::too_many_arguments,
        reason = "a system takes each resource and query it reads"
    )]
    pub(crate) fn run(
        books: StatBooks<'_>,
        index: Res<'_, EntityIndex>,
        params: Res<'_, ParamBook>,
        rate: Res<'_, MatchRate>,
        mut carriers: ResMut<'_, LiveCarriers>,
        mut units: ParamSet<
            '_,
            '_,
            (
                Query<
                    '_,
                    '_,
                    Entity,
                    (
                        With<UnitStats>,
                        Or<(
                            Changed<Level>,
                            Changed<Modifiers>,
                            Changed<StatusTags>,
                            Changed<UnitType>,
                            Added<UnitStats>,
                            Added<Dead>,
                        )>,
                        Allow<Unpredicted>,
                        Allow<Disabled>,
                    ),
                >,
                Query<
                    '_,
                    '_,
                    (
                        &StableId,
                        &UnitType,
                        &Level,
                        Option<&Modifiers>,
                        Option<&mut UnitTags>,
                        Option<&StatusTags>,
                        Has<Dead>,
                    ),
                    (With<UnitStats>, Allow<Unpredicted>, Allow<Disabled>),
                >,
                Query<
                    '_,
                    '_,
                    (&UnitType, &Level, &UnitStats),
                    (Allow<Unpredicted>, Allow<Disabled>),
                >,
                Query<'_, '_, &mut UnitStats, (Allow<Unpredicted>, Allow<Disabled>)>,
                Query<
                    '_,
                    '_,
                    (
                        Option<&mut MoveStep>,
                        Option<&mut TurnStep>,
                        Option<&mut AccelStep>,
                        UnitPools,
                    ),
                    Allow<Disabled>,
                >,
                Query<'_, '_, &mut Modifiers, Allow<Disabled>>,
            ),
        >,
        mut revived: Removals<'_, '_, Dead>,
        mut scratch: Local<'_, RefreshScratch>,
        mut visits: Local<'_, Vec<Entity>>,
    ) {
        let StatBooks {
            stats: book,
            pools: pool_book,
            modifiers: modifier_book,
            tags: tag_book,
        } = books;
        scratch.clear();
        visits.clear();
        visits.extend(units.p0().iter());
        visits.extend(revived.read());
        let ids = units.p1();
        let id_of = |entity| ids.get(entity).ok().map(|(&id, ..)| id);
        carriers.join_sources(&mut visits, id_of);
        // A tick refreshes several times, mostly with no unit to visit: a live change whose
        // source or carrier is gone is then forgotten at the next refresh that visits one.
        if visits.is_empty() {
            return;
        }
        carriers.forget(
            &visits,
            |id| index.get(id).is_some(),
            |entity| ids.contains(entity),
        );
        let granting = tag_book.granting();
        let mut refreshing = units.p1();
        for &entity in &*visits {
            let Ok((&id, &unit_type, level, modifiers, tags, status, dead)) =
                refreshing.get_mut(entity)
            else {
                continue;
            };
            let stacked = modifiers.into_iter().flat_map(Modifiers::stacked);
            let granted = modifier_book.granted(stacked, status.copied());
            let mut derived = tag_book.unit_tags(unit_type, granted);
            if dead {
                derived.tags = derived.tags.with(Dead::TAG.tag());
            }
            if let Some(mut tags) = tags {
                tags.set_if_neq(derived);
            }
            let immune = derived.immune;
            let takes_effect = TagEffect::new(granting, immune);
            let unit = Refreshing {
                id,
                entity,
                unit_type,
                level: level.get(),
            };
            scratch.add(&book, &modifier_book, unit, modifiers, |tags| {
                takes_effect.takes(tags)
            });
        }
        if scratch.units.is_empty() {
            return;
        }
        let sources = units.p2();
        let other = |id| {
            let (&unit_type, level, stats) = sources.get(index.get(id)?).ok()?;
            Some(ParamSource::of_parts(
                &book,
                unit_type,
                Some(level),
                Some(stats),
            ))
        };
        scratch.compute(&book, &params, other);
        let count = usize::from(book.len());
        let life = pool_book.life();
        let mut stats = units.p3();
        for (unit, refreshing) in scratch.units.iter().enumerate() {
            let Ok(mut stats) = stats.get_mut(refreshing.entity) else {
                continue;
            };
            let values = scratch.values(unit, count);
            // A unit with a live change refreshes with its source, mostly to the values it has.
            if stats.values() != values {
                stats.refill().extend_from_slice(values);
            }
        }
        Self::hold_effects(&scratch, (&book, &pool_book), life, *rate, &mut units.p4());
        // The value a live change last had is state, so a replay keeps it; its write marks a
        // change, which refreshes its carrier once more, to the value it now holds.
        let mut holders = units.p5();
        for term in scratch.lives() {
            let entity = scratch.units[term.unit as usize].entity;
            if let Some(source) = term.source() {
                carriers.add(source, entity);
            }
            if let Ok(mut modifiers) = holders.get_mut(entity) {
                let at = term.share as usize;
                if modifiers.share_value(at) != term.value {
                    modifiers.set_share_value(at, term.value);
                }
            }
        }
        carriers.sort();
    }

    /// Sets what holds the effect of each refreshed unit's stats, `scratch`'s values: how far it
    /// walks, turns and speeds up a tick at `rate`, and its pools' maxima, `life` the life pool's.
    /// A unit a client holds as the server sent it is no unit of `effects`, so a client writes
    /// nothing of it.
    fn hold_effects(
        scratch: &RefreshScratch,
        (book, pool_book): (&StatBook, &PoolBook),
        life: Option<PoolId>,
        rate: MatchRate,
        effects: &mut Query<
            '_,
            '_,
            (
                Option<&mut MoveStep>,
                Option<&mut TurnStep>,
                Option<&mut AccelStep>,
                UnitPools,
            ),
            Allow<Disabled>,
        >,
    ) {
        let count = usize::from(book.len());
        for (unit, refreshing) in scratch.units.iter().enumerate() {
            let Ok((step, turn, accel, pools)) = effects.get_mut(refreshing.entity) else {
                continue;
            };
            let values = scratch.values(unit, count);
            if let (Some(mut step), Some(value)) = (step, book.step(values, rate)) {
                step.set_if_neq(MoveStep::new(value).expect("a step is at least 0"));
            }
            if let (Some(mut turn), Some(value)) = (turn, book.turn_step(values, rate)) {
                turn.set_if_neq(TurnStep::new(value).expect("a turn step is at least 0"));
            }
            if let (Some(mut accel), Some(value)) = (accel, book.accel_step(values, rate)) {
                accel
                    .set_if_neq(AccelStep::new(value).expect("an acceleration step is at least 0"));
            }
            let mut pools = pools.of(life);
            for (pool, stats) in pool_book.iter() {
                let max = values[stats.max.index()].max(Num::EPSILON);
                pools.set_max(pool, max);
            }
        }
    }

    /// Adds each living unit's regen to its pools, a rider's out of the world among them
    /// (04-capabilities/stats.md, A rider regenerates): each pool's `regen` stat a second, and its
    /// `regen_share` stat's share of its maximum a second, rounded down, the tick rate's share a
    /// tick, the remainder carried so a second gains exactly the regen
    /// (04-capabilities/stats.md, A pool regains a share of its maximum).
    pub(crate) fn regenerate(
        (pool_book, rate): (Res<'_, PoolBook>, Res<'_, MatchRate>),
        mut units: Query<
            '_,
            '_,
            (&UnitStats, UnitPools),
            (
                Or<(With<Life>, With<Pools>)>,
                Without<Dead>,
                Allow<Disabled>,
            ),
        >,
    ) {
        let hz = rate.hz().get();
        let life = pool_book.life();
        for (stats, pools) in &mut units {
            let values = stats.values();
            let mut pools = pools.of(life);
            for (pool, stats) in pool_book.iter() {
                if stats.regen.is_none() && stats.regen_share.is_none() {
                    continue;
                }
                let regen = stats.regen.map_or(Num::ZERO, |regen| values[regen.index()]);
                let share = stats.regen_share.map_or(Num::ZERO, |share| {
                    let max = values[stats.max.index()];
                    max.saturating_mul(values[share.index()], Rounding::Floor)
                });
                pools.regen(pool, regen.saturating_add(share), hz);
            }
        }
    }
}
