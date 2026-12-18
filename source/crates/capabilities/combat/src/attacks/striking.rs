use bevy_ecs::query::{Has, With, Without};
use bevy_ecs::system::{Local, Query, Res, ResMut};
use campfire_actions::{
    ActionBook, ActionProgress, ActionSlots, ActionTarget, AttackAim, Cooldowns, InProgress, Payer,
    ProgressIndexes, Purse, Shot, ShotDamage, Shots, SlotCommit, SlotTimes,
};
use campfire_declarations::{ById, RoleForm};
use campfire_geometry::Shape;
use campfire_math::Num;
use campfire_players::{PlayerResources, PlayerRows, PlayerRowsMut};
use campfire_sim::{EntityIndex, Position, SimRng, TickClock};
use campfire_stats::{PoolBook, UnitPools, UnitStats};
use campfire_units::{
    Acting, AimOffset, Body, BreakTicks, Dead, Due, Facing, ForcedMove, MatchDecks, MatchGround,
    Owner,
};
use campfire_values::{ActionId, Allegiance, Motion, TagSet, Team, UnitTags, UnitType};

use crate::attacks::Attacks;
use crate::clip_shots::ClipShots;
use crate::damage::{Damage, DamageCause};
use crate::fired_units::{FiredUnit, FiredUnits};
use crate::held_hits::{HeldHits, HeldStrike};
use crate::pass_queue::PassQueue;
use crate::shot_end::ShotEnd;
use crate::splash_shot::SplashShot;
use crate::streak_shots::{FiredShot, StreakShot, StreakShots};
use crate::swell::SwellShare;
use crate::turret::Turret;
use crate::turret::turret_aim::TurretAim;
use crate::volley::{GoingOff, Volley};
use crate::weapon::{PeriodAsk, Weapon};
use crate::wielded::Wielded;
use crate::{PATTERN_STREAM, PERIOD_STREAM, ROLL_STREAM, SCATTER_STREAM};

/// The parts of a unit a strike aims at: its place, its tags, its body, and where shots at it
/// aim, behind it while they miss it.
type AimedUnit = (
    &'static Position,
    Option<&'static UnitTags>,
    Option<&'static Body>,
    Option<&'static Facing>,
    Option<&'static AimOffset>,
);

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
        for FiredUnit { unit, .. } in fired.drain() {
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
    /// weapon for its unit's streak, and each unit that fired, with its target, for the record of
    /// a stealth's and its target gains. A windup whose attacker's tags keep it from attacking, or
    /// that no longer affords its cost, stops instead, and spends nothing. A client that predicts
    /// the attack only makes the weapon ready again and counts its clip, as
    /// the damage, the launch and the cost come from the server, so it holds no held hits, which
    /// the server alone computes. An attacker that lives no more strikes nothing, as one its tags
    /// keep from attacking. A shot of a weapon of barrels takes its launch after the strike, on
    /// the server (04-capabilities/combat.md, A shot leaves its weapon's barrel). A shot of a
    /// weapon its unit's turret sweeps lets the turret sweep, on every host that strikes
    /// (04-capabilities/combat.md, A turret may sweep as it fires).
    pub(crate) fn strike<F: RoleForm>(
        (clock, rng, (book, weapons, turrets), life): (
            TickClock<'_>,
            Res<'_, SimRng>,
            (
                Res<'_, ActionBook>,
                Res<'_, ById<ActionId, Weapon>>,
                Res<'_, ById<UnitType, Turret>>,
            ),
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
                (
                    &mut ClipShots,
                    Option<&Body>,
                    &Team,
                    Option<&UnitType>,
                    Option<&mut TurretAim>,
                ),
            ),
            (Without<Dead>, Acting),
        >,
        (index, aims, dead, (ground, decks), mut held): (
            Res<'_, EntityIndex>,
            Query<'_, '_, AimedUnit, Without<Dead>>,
            Query<'_, '_, (), With<Dead>>,
            (Res<'_, MatchGround>, Res<'_, MatchDecks>),
            Option<ResMut<'_, HeldHits>>,
        ),
        (mut going, mut indexes, mut streaks, mut fired_units, (mut splashes, mut ends)): (
            Local<'_, Vec<GoingOff>>,
            ProgressIndexes<'_>,
            ResMut<'_, StreakShots>,
            Option<ResMut<'_, FiredUnits>>,
            (
                Option<ResMut<'_, Due<SplashShot>>>,
                Option<ResMut<'_, Due<ShotEnd>>>,
            ),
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
                (mut clips, body, &team, unit_type, turret_aim),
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
            let turret = unit_type.and_then(|&unit_type| turrets.get(unit_type));
            if let (Some(turret), Some(mut aim), Some(going)) =
                (turret, turret_aim, progress.in_progress())
                && turret.sweep(slots, going.slot()).is_some()
            {
                *aim = aim.fired(turret, now);
            }
            // The place of its pattern the shot aims at, drawn among those its clip has not
            // used, which the clip keeps, on every host (09-zero-hour.md, The Scud Storm is an
            // attack its power orders).
            let place = weapon.pattern().and_then(|pattern| {
                pattern.place(clips.used(action), |count| {
                    rng.open(PATTERN_STREAM, source).below(count)
                })
            });
            let clip = weapon.clip(stats, rank);
            let reloads = clip.is_some_and(|clip| clips.shoot(action, clip, place));
            let ready = match clip {
                Some(clip) if reloads => clip.reload,
                _ => {
                    let ask = PeriodAsk {
                        stats,
                        rank,
                        windup: values.windup,
                        hz: clock.rate().hz().get(),
                    };
                    weapon.period(ask, |count| rng.open(PERIOD_STREAM, source).below(count))
                }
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
                fired_units.push(FiredUnit {
                    unit: entity,
                    action,
                    target,
                });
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
            // A shot at a unit whose shots miss aims at its point along its facing, 0° for one of
            // none, at the ground's point, as Zero Hour's shot drops its victim for that point
            // (04-capabilities/combat.md, A shot at an attacking jet aims behind it).
            let shot = match target {
                AttackAim::Enemy(unit) | AttackAim::Forced(unit) => index
                    .get(unit)
                    .and_then(|unit| aims.get(unit).ok())
                    .and_then(|(position, .., facing, offset)| {
                        let facing = facing.copied().unwrap_or(Facing::of(Num::ZERO));
                        offset?.aim(position.get(), facing)
                    })
                    .map_or(target, AttackAim::Ground),
                AttackAim::Ground(_) => target,
            };
            if let Some(unit_type) = wielded.projectile {
                // Where the shot aims and the tags its scatter reads: its unit's, while it lives,
                // or the ground's point, of no tags.
                let aimed = match shot {
                    AttackAim::Ground(at) => Some((at, TagSet::NONE)),
                    AttackAim::Enemy(unit) | AttackAim::Forced(unit) => index
                        .get(unit)
                        .and_then(|unit| aims.get(unit).ok())
                        .map(|(position, tags, ..)| {
                            let tags = tags.map_or_else(TagSet::default, |tags| tags.tags);
                            (position.get(), tags)
                        }),
                };
                // A shot at a place of its pattern aims at the ground there, of no tags, as Zero
                // Hour's drops its victim for the pattern's point.
                let patterned = weapon.pattern().zip(place).zip(aimed);
                let patterned = patterned.map(|((pattern, place), (position, _))| {
                    decks.strayed(&ground, position, pattern.point(place, position))
                });
                let aimed = patterned.map_or(aimed, |at| Some((at, TagSet::NONE)));
                let scattered = weapon.scatter().zip(aimed).and_then(|(scatter, aimed)| {
                    let (position, tags) = aimed;
                    let shot = scatter.shot(position, tags, || {
                        let mut draws = rng.open(SCATTER_STREAM, source);
                        [draws.fraction(), draws.fraction()]
                    });
                    shot.map(|shot| decks.strayed(&ground, position, shot.point))
                });
                let target = match (scattered.or(patterned), shot) {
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
            } else {
                let allegiance = Allegiance {
                    team,
                    owner: owner.map(|owner| owner.player_slot()),
                };
                // Where the hit aims, the body there and the tags its scatter reads: its target's,
                // while it stands, or the ground's point, of no tags.
                let aimed = match shot {
                    AttackAim::Ground(at) => Some((at, None, TagSet::NONE)),
                    AttackAim::Enemy(unit) | AttackAim::Forced(unit) => index
                        .get(unit)
                        .and_then(|unit| aims.get(unit).ok())
                        .map(|(position, tags, body, ..)| {
                            let tags = tags.map_or_else(TagSet::default, |tags| tags.tags);
                            (position.get(), body, tags)
                        }),
                };
                // A scattered hit strikes the ground where it falls, at the ground's point, or
                // past its splash's reach of its unit; nearer, it strikes the unit, as Zero Hour's
                // laser hits its victim within its damage's radius (04-capabilities/combat.md, An
                // attack may scatter).
                let reach = weapon
                    .splash()
                    .map_or(Num::ZERO, |splash| splash.reach().get());
                let missed = weapon.scatter().zip(aimed).and_then(|(scatter, aimed)| {
                    let (position, _, tags) = aimed;
                    let scattered = scatter.shot(position, tags, || {
                        let mut draws = rng.open(SCATTER_STREAM, source);
                        [draws.fraction(), draws.fraction()]
                    });
                    scattered
                        .filter(|scattered| shot.unit().is_none() || scattered.miss > reach)
                        .map(|scattered| decks.strayed(&ground, position, scattered.point))
                });
                // Where the hit strikes, and the body there. A weapon of no projectile and no
                // splash at the ground strikes no unit (04-capabilities/combat.md, A shot at the
                // ground lands at its point).
                let struck = match missed {
                    Some(at) => Some((at, None)),
                    None => aimed.map(|(position, body, _)| (position, body)),
                };
                let unit = shot.unit().filter(|_| missed.is_none());
                // A slow weapon's hit lands later, as far from its target as it shot; a splash at
                // its source goes off about its attacker at once, whatever its target
                // (04-capabilities/combat.md, A splash may go off at its source).
                let at_source = weapon.splash().is_some_and(|splash| splash.at_source);
                let delay = struck
                    .filter(|_| !at_source)
                    .and_then(|(position, aimed_body)| {
                        let at = Body::center(aimed_body, position, &ground);
                        let distance = (at - Body::center(body, from.get(), &ground)).length();
                        weapon.delay(distance, clock.rate().hz().get())
                    });
                let struck = if at_source {
                    Some((from.get(), None))
                } else {
                    struck
                };
                let cause = DamageCause::Attack {
                    roll,
                    rank,
                    allegiance,
                };
                let damage = ShotDamage {
                    action,
                    rank,
                    amount,
                    outer: weapon.outer_amount(stats, rank),
                    kind: weapon.kind,
                    roll,
                };
                let suicide = Damage::suicide(weapon, source, action, cause);
                // Its shot ends where it strikes, as a projectile's where it lands
                // (04-capabilities/combat.md, A weapon's end may run a list).
                let end = struck.filter(|_| weapon.ends).map(|(at, _)| {
                    HeldStrike::End(ShotEnd {
                        source,
                        allegiance,
                        damage,
                        at,
                    })
                });
                let strike = match (weapon.splash(), struck, unit) {
                    (Some(_), Some((position, _)), _) => Some(HeldStrike::Splash(SplashShot {
                        source,
                        allegiance,
                        damage,
                        position,
                        shape: Shape::POINT,
                        kin: weapon.kin(unit_type.copied()),
                        swell: SwellShare::WHOLE,
                    })),
                    // A suicide of no splash strikes its unit alone.
                    (None, _, Some(target)) if suicide.is_none() => {
                        Some(HeldStrike::Unit(Damage {
                            source: Some(source),
                            target,
                            amount,
                            kind: weapon.kind,
                            cause,
                            action: Some(action),
                            depth: 0,
                            hit: None,
                        }))
                    }
                    (Some(_), None, _) | (None, _, _) => None,
                };
                // A suicide spends its attacker as its hit lands, whether or not it strikes a unit
                // (04-capabilities/combat.md, An attack may spend its unit).
                let strikes = strike
                    .into_iter()
                    .chain(suicide.map(HeldStrike::Unit))
                    .chain(end);
                for strike in strikes {
                    match (strike, delay) {
                        (strike, Some(delay)) => held
                            .as_mut()
                            .expect("a server's match, which strikes, holds its held hits")
                            .hold(now.after(delay), strike),
                        (HeldStrike::Unit(damage), None) => queue.push_damage(damage, now),
                        (HeldStrike::Splash(shot), None) => splashes
                            .as_mut()
                            .expect(
                                "a server's match of a splash of no projectile holds its splashes",
                            )
                            .push(shot),
                        (HeldStrike::End(end), None) => {
                            if let Some(ends) = ends.as_mut() {
                                ends.push(end);
                            }
                        }
                    }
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
