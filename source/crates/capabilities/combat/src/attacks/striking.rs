use bevy_ecs::query::{Has, With, Without};
use bevy_ecs::system::{Local, Query, Res, ResMut};
use campfire_actions::{
    ActionBook, ActionProgress, ActionSlots, ActionTarget, AttackAim, Cooldowns, InProgress, Payer,
    ProgressIndexes, Purse, Shot, ShotDamage, Shots, SlotCommit, SlotTimes,
};
use campfire_declarations::{ById, RoleForm};
use campfire_players::{PlayerResources, PlayerRows, PlayerRowsMut};
use campfire_sim::{EntityIndex, Position, SimRng, TickClock};
use campfire_stats::{PoolBook, UnitPools, UnitStats};
use campfire_units::{Acting, Body, BreakTicks, Dead, ForcedMove, MapBook, Owner};
use campfire_values::{ActionId, Allegiance, Motion, TagSet, Team, UnitTags};

use crate::attacks::Attacks;
use crate::clip_shots::ClipShots;
use crate::damage::{Damage, DamageCause};
use crate::fired_units::FiredUnits;
use crate::held_hits::HeldHits;
use crate::pass_queue::PassQueue;
use crate::streak_shots::{FiredShot, StreakShot, StreakShots};
use crate::volley::{GoingOff, Volley};
use crate::weapon::Weapon;
use crate::wielded::Wielded;
use crate::{ROLL_STREAM, SCATTER_STREAM};

/// The strike of each attack whose windup ended, in Hit, after its attacker's toggles took their
/// pay.
#[derive(Debug)]
pub(crate) struct Striking;

impl Striking {
    /// Pays, for each attack of the tick's volley that strikes, as its events and its strike
    /// test it, its attacker's toggles that cost an attack; one its pools cannot pay and still
    /// afford the attack's own cost turns off, before the attack's events, so the attack strikes.
    /// Only the server pays them, as a client's pools come from the server.
    pub(crate) fn pay_attack_toggles(
        ((book, weapons), life, volley): (
            (Res<'_, ActionBook>, Res<'_, ById<ActionId, Weapon>>),
            Res<'_, PoolBook>,
            Res<'_, Volley>,
        ),
        resources: PlayerRows<'_, '_, PlayerResources>,
        mut attackers: Query<
            '_,
            '_,
            (
                (&ActionSlots, &ActionProgress),
                &mut SlotTimes,
                Option<&UnitTags>,
                Has<ForcedMove>,
                UnitPools,
                Option<&Owner>,
            ),
            (Without<Dead>, Acting),
        >,
    ) {
        let life = life.life();
        for off in volley.iter() {
            let Ok(((slots, progress), mut times, tags, forced, pools, owner)) =
                attackers.get_mut(off.entity)
            else {
                continue;
            };
            if !pools.lives() {
                continue;
            }
            let mut pools = pools.of(life);
            let purse = Purse::of(pools.read(), resources.of(owner));
            let wielded = Attacks::wielded(&book, &weapons, slots, progress);
            if wielded.strikes(tags, Motion::of(forced), purse) {
                times.pay_attack_toggles(slots, &book, &mut pools, &wielded.values.cost);
            }
        }
    }

    /// Records the tick's shots on each unit of a stealth that fired, on the server, after the
    /// strikes (04-capabilities/vision.md, A break comes by a contract).
    pub(crate) fn record_fire(
        clock: TickClock<'_>,
        mut fired: ResMut<'_, FiredUnits>,
        mut units: Query<'_, '_, &mut BreakTicks>,
    ) {
        let now = clock.start();
        for unit in fired.drain() {
            if let Ok(mut ticks) = units.get_mut(unit) {
                ticks.fire(now);
            }
        }
    }

    /// Delivers each attack whose windup ends this tick, in the order of its attacker's stable id:
    /// it queues the damage of its weapon, its damage stat or its own amount, of its kind, or a
    /// shot when the weapon fires a projectile, which `projectiles` launches, as the load gives
    /// such a weapon only to a match with projectiles: at its target, or at the point of the
    /// ground its scatter draws, for a living target or the ground's point, which a weapon of no
    /// projectile does not strike. Each draws its roll now, at least 0 and
    /// less than 1, which `calc_damage` reads. The weapon's cost is paid, in pools and its
    /// player's resources, and it is ready again a period from the attack's start, its own or the
    /// tick rate over its rate stat; a shot that empties its clip makes it ready its reload from
    /// the attack's start instead, its clip full again; the server lists the shot of a streak
    /// weapon for its unit's streak, and each unit that fired for the record of a stealth's. A windup
    /// whose attacker's tags keep it from attacking, or
    /// that no longer affords its cost, stops instead, and spends nothing. A
    /// client that predicts the attack only makes the weapon ready again and counts its clip, as
    /// the damage, the launch and the cost come from the server, so it holds no held hits, which
    /// the server alone computes. An attacker that lives no more strikes nothing, as one its tags
    /// keep from attacking. A shot of a weapon of barrels takes its launch after the strike, on
    /// the server (04-capabilities/combat.md, A shot leaves its weapon's barrel).
    pub(crate) fn strike<F: RoleForm>(
        (clock, rng, (book, weapons), life): (
            TickClock<'_>,
            Res<'_, SimRng>,
            (Res<'_, ActionBook>, Res<'_, ById<ActionId, Weapon>>),
            Res<'_, PoolBook>,
        ),
        (mut queue, mut fired, mut resources, mut volley): (
            ResMut<'_, PassQueue>,
            ResMut<'_, Shots>,
            PlayerRowsMut<'_, '_, PlayerResources>,
            ResMut<'_, Volley>,
        ),
        mut attackers: Query<
            '_,
            '_,
            (
                &Position,
                (&ActionSlots, &mut ActionProgress),
                &mut SlotTimes,
                Option<&UnitStats>,
                UnitPools,
                Option<&UnitTags>,
                Has<ForcedMove>,
                Option<&Owner>,
                (&mut ClipShots, Option<&Body>, &Team),
            ),
            (Without<Dead>, Acting),
        >,
        (index, aims, dead, map, mut held): (
            Res<'_, EntityIndex>,
            Query<'_, '_, (&Position, Option<&UnitTags>, Option<&Body>), Without<Dead>>,
            Query<'_, '_, (), With<Dead>>,
            Res<'_, MapBook>,
            Option<ResMut<'_, HeldHits>>,
        ),
        (mut going, mut indexes, mut streaks, mut fired_units): (
            Local<'_, Vec<GoingOff>>,
            ProgressIndexes<'_>,
            ResMut<'_, StreakShots>,
            Option<ResMut<'_, FiredUnits>>,
        ),
    ) {
        let now = clock.start();
        let life = life.life();
        volley.take(&mut going);
        for &GoingOff {
            attacker: source,
            entity,
            target,
        } in &*going
        {
            let Ok((
                &from,
                (slots, mut progress),
                mut times,
                stats,
                pools,
                tags,
                forced,
                owner,
                (mut clips, body, &team),
            )) = attackers.get_mut(entity)
            else {
                // Only a death or a despawn takes an attacker out of reach: a living one that
                // lacks a part the strike reads, as a client's of no `ClipShots`, would hold its
                // windup due in each tick and strike never.
                debug_assert!(
                    index.get(source) != Some(entity) || dead.contains(entity),
                    "attacker {source:?} lacks a part the strike reads"
                );
                indexes.hold_resolve(source, entity);
                continue;
            };
            let lives = pools.lives();
            let pools = pools.of(life);
            let purse = Purse::of(pools.read(), resources.of(owner));
            let wielded = Attacks::wielded(&book, &weapons, slots, &progress);
            let dues = &mut indexes.of(source, entity);
            if !lives || !wielded.strikes(tags, Motion::of(forced), purse) {
                progress.interrupt(dues);
                continue;
            }
            let Wielded {
                action,
                rank,
                weapon,
                values,
                resource_cost,
                ..
            } = wielded;
            let stats = stats.map_or(&[][..], UnitStats::values);
            // The tick it started in, which it keeps: its weapon's windup may be another by now,
            // as its slot learned a rank.
            let started = progress
                .in_progress()
                .and_then(InProgress::started)
                .expect("an attack going off started");
            let period = weapon.period(stats, rank, values.windup, clock.rate().hz().get());
            let clip = weapon.clip(stats, rank);
            let reloads = clip.is_some_and(|clip| clips.shoot(action, clip));
            let ready = match clip {
                Some(clip) if reloads => clip.reload,
                _ => period,
            };
            let ready_at = started.after(ready);
            Cooldowns::of(&mut times, None).commit(SlotCommit {
                slot: wielded.slot,
                now,
                ready_at,
                charges: values.charges,
                toggle: false,
                player: None,
            });
            progress.end(dues);
            if F::PREDICTS {
                continue;
            }
            if let Some(fired_units) = fired_units.as_deref_mut() {
                fired_units.push(entity);
            }
            if weapon.streak.is_some() {
                streaks.push(FiredShot {
                    unit: source,
                    entity,
                    shot: StreakShot {
                        weapon: action,
                        target,
                        now,
                        ready: ready_at,
                    },
                });
            }
            let amount = weapon.damage(stats, rank);
            let roll = rng.open(ROLL_STREAM, source).fraction();
            if let Some(unit_type) = wielded.projectile {
                // Where the shot aims and the tags its scatter reads: its unit's, while it lives,
                // or the ground's point, of no tags.
                let aimed = match target {
                    AttackAim::Ground(at) => Some((at, TagSet::NONE)),
                    AttackAim::Enemy(unit) | AttackAim::Forced(unit) => index
                        .get(unit)
                        .and_then(|unit| aims.get(unit).ok())
                        .map(|(position, tags, _)| {
                            let tags = tags.map_or_else(TagSet::default, |tags| tags.tags);
                            (position.get(), tags)
                        }),
                };
                let scattered = weapon.scatter().zip(aimed).and_then(|(scatter, aimed)| {
                    let (position, tags) = aimed;
                    scatter.point(position, tags, || {
                        let mut draws = rng.open(SCATTER_STREAM, source);
                        [draws.fraction(), draws.fraction()]
                    })
                });
                let target = match (scattered, target) {
                    (Some(at), _) | (None, AttackAim::Ground(at)) => ActionTarget::Point(at),
                    (None, AttackAim::Enemy(unit) | AttackAim::Forced(unit)) => {
                        ActionTarget::Unit(unit)
                    }
                };
                fired.fire(Shot {
                    source,
                    from: from.get(),
                    launch: None,
                    target,
                    unit_type,
                    damage: ShotDamage {
                        action,
                        rank,
                        amount,
                        outer: weapon.outer_amount(stats, rank),
                        kind: weapon.kind,
                        roll,
                    },
                });
            } else if let Some(target) = target.unit() {
                // A weapon of no projectile at the ground strikes no unit
                // (04-capabilities/combat.md, A shot at the ground lands at its point).
                let damage = Damage {
                    source: Some(source),
                    target,
                    amount,
                    kind: weapon.kind,
                    cause: DamageCause::Attack {
                        roll,
                        rank,
                        allegiance: Allegiance {
                            team,
                            owner: owner.map(|owner| owner.player_slot()),
                        },
                    },
                    action: Some(action),
                    depth: 0,
                    hit: None,
                };
                // A slow weapon's hit lands later, as far from its target as it shot.
                let aimed = index.get(target).and_then(|target| aims.get(target).ok());
                let delay = aimed.and_then(|(position, _, aimed_body)| {
                    let at = Body::center(aimed_body, position.get(), &map);
                    let distance = (at - Body::center(body, from.get(), &map)).length();
                    weapon.delay(distance, clock.rate().hz().get())
                });
                match delay {
                    Some(delay) => held
                        .as_mut()
                        .expect("a server's match, which strikes, holds its held hits")
                        .hold(now.after(delay), damage),
                    None => queue.push_damage(damage, now),
                }
            }
            let mut held = resources.of_mut(owner);
            let payer = Payer::of(pools, held.as_deref_mut());
            payer.pay(&values.cost, resource_cost);
        }
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use bevy_ecs::system::RunSystemOnce;
    use bevy_ecs::world::World;
    use campfire_declarations::ServerForm;

    use crate::Combat;
    use crate::attacks::striking::Striking;
    use crate::volley::Volley;

    impl Combat {
        /// Strikes with each attack whose windup ended, as the server's strike set does once the
        /// tick's attacks paid: for a test that strikes outside a tick.
        pub fn strike_now(world: &mut World) {
            world.run_system_once(Volley::collect).unwrap();
            world
                .run_system_once(Striking::strike::<ServerForm>)
                .unwrap();
        }
    }
}
