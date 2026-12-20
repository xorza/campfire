use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::lifecycle::Remove;
use bevy_ecs::observer::On;
use bevy_ecs::query::{Has, Without};
use bevy_ecs::system::{Local, Query, Res, ResMut};
use bevy_ecs::world::World;
use campfire_actions::{ActionBook, Targets};
use campfire_common::{Tick, Ticks};
use campfire_declarations::{ById, ServerForm};
use campfire_geometry::Placed;
use campfire_math::RngStream;
use campfire_sim::{
    DueIndex, DueUnit, Position, SimComponent, SimRng, StableId, TickClock, TimedKept,
    TimedProcess, TimedRuns,
};
use campfire_states::{NotSent, Replication};
use campfire_stats::UnitStats;
use campfire_units::{Acting, Body, Dead, Due, Owner, Unfinished, UnitEntity, UnitsNear};
use campfire_values::{ActionId, Allegiance, Rank, TagSet, Team, UnitTags, UnitType};
use campfire_visibility::DataKind;
use campfire_vision::SeenTargets;
use serde::{Deserialize, Serialize};

use crate::defense_scan::{DefenseScan, Track};
use crate::defense_shots::{DefenseShot, DefenseShots};
use crate::own_shot::{OwnShot, ShotAt};
use crate::pass_queue::PassQueue;
use crate::pulse_spread::PulseSpread;
use crate::pulses::{Pulse, PulseAim, Pulses};
use crate::shot_end::ShotEnd;
use crate::splash_shot::SplashShot;
use crate::swell::SwellShare;
use crate::swelling::Swelling;
use crate::weapon::{ClipRule, PeriodAsk, Weapon};

/// The random stream a pulse's roll draws from, for its unit in its tick, apart from its attacks'
/// rolls, so a unit that attacks and pulses in one tick draws two.
const PULSE_STREAM: RngStream = RngStream::new("combat.pulse");

/// When each pulse of its unit's type fires next, in its type's order, the shots it fired since
/// its clip was last full, and a defense's scans and target (04-capabilities/combat.md, A type
/// may fire at its place; 04-capabilities/combat.md, A type may defend with a weapon of its
/// own). It comes with its unit's spawn, its first shots its delays after, a defense's first scan
/// at once; its insert hook pushes its unit into the index of the pulses due, a restore's too.
/// State of the server alone.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[component(on_insert = DueIndex::<Self>::pushed)]
#[serde(transparent)]
pub struct PulseTimes(Vec<PulseTime>);

/// A pulse's first shot, from which its shots spread, its next shot, none once a spread fired its
/// count, its shots since its clip was last full, 0 for a weapon of no clip, or a spread's shots,
/// and, for a defense alone, its scans and the unit it tracks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct PulseTime {
    start: Tick,
    next: Option<Tick>,
    fired: u16,
    track: Option<Track>,
}

impl PulseTime {
    /// The tick it is due at: its next shot, none once its spread is spent, or a defense's next
    /// scan, or its next shot when that comes first and it tracks a unit, which may be past, as it
    /// waits for its unit within range.
    fn due(&self) -> Option<Tick> {
        match self.track {
            None => self.next,
            Some(Track {
                scan,
                target: Some(_),
            }) => Some(self.next.map_or(scan, |next| scan.min(next))),
            Some(Track { scan, target: None }) => Some(scan),
        }
    }

    /// Counts a shot at `now` of a weapon of `clip`: it is ready again its `period` later, its
    /// reload when the shot empties its clip, which is then full again.
    fn shot(&mut self, clip: Option<ClipRule>, now: Tick, period: impl FnOnce() -> Ticks) {
        let ready = match clip {
            Some(clip) if self.fired + 1 >= clip.shots.get() => {
                self.fired = 0;
                clip.reload
            }
            Some(_) => {
                self.fired += 1;
                period()
            }
            None => period(),
        };
        self.next = Some(now.after(ready));
    }

    /// Counts a shot of `spread`: its next is the spread's next, none past its count.
    fn spread_shot(&mut self, spread: PulseSpread) {
        self.fired += 1;
        self.next = spread.at(self.start, self.fired);
    }
}

impl PulseTimes {
    /// The times of a unit of `pulses` that spawns at `now`: each pulse's first shot its delay
    /// later, and each defense's first scan now.
    pub fn start(pulses: &Pulses, now: Tick) -> Self {
        let times = pulses.iter().map(|pulse| PulseTime {
            start: now.after(pulse.delay),
            next: Some(now.after(pulse.delay)),
            fired: 0,
            track: match pulse.aim {
                PulseAim::Place => None,
                PulseAim::Defense(_) => Some(Track {
                    scan: now,
                    target: None,
                }),
            },
        });
        Self(times.collect())
    }

    /// The tick its first pulse is due at, none once each is spent.
    fn next(&self) -> Option<Tick> {
        self.0.iter().filter_map(PulseTime::due).min()
    }

    /// Fires each pulse of each unit due, by stable id, then each of its pulses in its type's
    /// order, of an attack whose `when` the unit's tags meet: a pulse due, about the unit's place;
    /// a defense, at the unit it tracks, as its scan chooses it (`DefenseScan::defend`). A pulse
    /// whose `when` they do not meet neither fires nor scans, and looks again the next tick
    /// (04-capabilities/combat.md, A pulse fires under its attack's when). A shot is the weapon's
    /// splash about where it strikes, as a hit of no projectile struck there, or a defense's weapon
    /// of no splash's damage to its target, its damage for its unit's stats at the first rank with
    /// the roll it draws, a swelling pulse's rings the share its swell reaches by its unit's
    /// swell's clock (04-capabilities/combat.md, A pulse may swell); then the pulse is ready again
    /// (`PulseTime::shot`), or its spread's next shot comes, and a defense's shot is its unit's
    /// last of it. A unit that died, is unfinished or is out of the world leaves the index, which
    /// its life, its completion or its return pushes it into again; one of no team leaves it for
    /// good, as it acts for no allegiance.
    pub(crate) fn fire(
        (clock, rng, (actions, weapons), pulses): (
            TickClock<'_>,
            Res<'_, SimRng>,
            (Res<'_, ActionBook>, Res<'_, ById<ActionId, Weapon>>),
            Res<'_, ById<UnitType, Pulses>>,
        ),
        (mut index, (mut splashes, mut ends), mut queue, mut due): (
            ResMut<'_, DueIndex<Self>>,
            (
                ResMut<'_, Due<SplashShot>>,
                Option<ResMut<'_, Due<ShotEnd>>>,
            ),
            ResMut<'_, PassQueue>,
            Local<'_, Vec<DueUnit>>,
        ),
        (targets, seen, near): (
            Targets<'_, '_>,
            SeenTargets<'_, '_, ServerForm>,
            UnitsNear<'_>,
        ),
        mut units: Query<
            '_,
            '_,
            (
                (
                    &Position,
                    Option<&Body>,
                    Option<&UnitTags>,
                    Option<&Swelling>,
                ),
                &UnitType,
                &Team,
                Option<&Owner>,
                Option<&UnitStats>,
                &mut Self,
                Option<&mut DefenseShots>,
            ),
            (Without<Dead>, Without<Unfinished>, Acting),
        >,
    ) {
        let now = clock.start();
        let hz = clock.rate().hz().get();
        due.clear();
        index.take_due(now, &mut due);
        for &DueUnit { id, entity } in &*due {
            let Ok((
                (position, body, tags, swelling),
                &unit_type,
                &team,
                owner,
                stats,
                mut times,
                mut shots,
            )) = units.get_mut(entity)
            else {
                continue;
            };
            let holder = tags.map_or_else(TagSet::default, |tags| tags.tags);
            let pulses = pulses
                .get(unit_type)
                .expect("a unit of pulse times is of a type of pulses");
            let stats = stats.map_or(&[][..], UnitStats::values);
            let allegiance = Allegiance {
                team,
                owner: owner.map(|&owner| owner.player_slot()),
            };
            let scan = DefenseScan {
                id,
                team,
                from: Placed::new(position.get(), Body::shape_of(body)),
                targets: &targets,
                seen: &seen,
                near: &near,
            };
            let mut rolls = rng.open(PULSE_STREAM, id);
            let mut defense = 0;
            for (pulse, time) in pulses.iter().zip(&mut times.0) {
                let Pulse {
                    action,
                    aim,
                    swell,
                    spread,
                    ..
                } = pulse;
                let attack = actions
                    .get(*action)
                    .expect("a pulse's attack is in the book");
                if !attack.usable_by(holder) {
                    defense += usize::from(matches!(aim, PulseAim::Defense(_)));
                    continue;
                }
                let ready = time.next.is_some_and(|next| next <= now);
                let struck = match aim {
                    PulseAim::Place => ready.then(|| ShotAt::Place(position.get())),
                    PulseAim::Defense(defense_of) => {
                        let range = attack.values(Rank::FIRST).range;
                        let track = time.track.as_mut().expect("a defense's time tracks");
                        let struck = scan.defend(defense_of, range, track, ready, now);
                        if let Some(unit) = struck {
                            let shot = DefenseShot {
                                tick: now,
                                target: unit.id,
                            };
                            let shots = shots.as_mut().expect("a unit of defenses holds its shots");
                            shots.fired(defense, shot);
                        }
                        defense += 1;
                        struck.map(|unit| ShotAt::Unit {
                            unit: unit.id,
                            at: unit.position,
                        })
                    }
                };
                let Some(struck) = struck else {
                    continue;
                };
                let shot = OwnShot {
                    source: id,
                    unit_type,
                    place: position.get(),
                    allegiance,
                    action: *action,
                    weapon: weapons.get(*action).expect("a pulse's attack has a weapon"),
                    stats,
                    roll: rolls.fraction(),
                    swell: swell.map_or(SwellShare::WHOLE, |swell| {
                        let swelling = swelling.expect("a unit of a swelling pulse swells");
                        swelling.share(swell, now)
                    }),
                };
                shot.fire(
                    struck,
                    (&mut splashes, ends.as_deref_mut()),
                    &mut queue,
                    now,
                );
                if let Some(spread) = spread {
                    time.spread_shot(*spread);
                    continue;
                }
                let ask = PeriodAsk {
                    stats,
                    rank: Rank::FIRST,
                    windup: Ticks::ZERO,
                    hz,
                };
                let clip = shot.weapon.clip(stats, Rank::FIRST);
                time.shot(clip, now, || {
                    shot.weapon.period(ask, |count| rolls.below(count))
                });
            }
            if let Some(next) = times.next() {
                index.push(next, id, entity);
            }
        }
    }

    /// Pushes the unit whose `Dead` goes into the index of the pulses due, unless it is
    /// unfinished: an observer of `Dead`'s removal, which runs while the unit is still dead, so
    /// `due` would read no time.
    pub(crate) fn revived(
        removed: On<'_, '_, Remove<Dead>>,
        units: Query<'_, '_, (&StableId, &Self, Has<Unfinished>)>,
        index: Option<ResMut<'_, DueIndex<Self>>>,
    ) {
        let entity = removed.entity;
        Self::resume(entity, units.get(entity).ok(), index);
    }

    /// Pushes the unit whose `Unfinished` goes into the index of the pulses due, unless it is
    /// dead, as its building completes.
    pub(crate) fn finished(
        removed: On<'_, '_, Remove<Unfinished>>,
        units: Query<'_, '_, (&StableId, &Self, Has<Dead>)>,
        index: Option<ResMut<'_, DueIndex<Self>>>,
    ) {
        let entity = removed.entity;
        Self::resume(entity, units.get(entity).ok(), index);
    }

    /// Pushes `entity`, of `unit`, at its next pulse, when it holds pulse times and not the other
    /// mark that keeps it out.
    fn resume(
        entity: Entity,
        unit: Option<(&StableId, &Self, bool)>,
        index: Option<ResMut<'_, DueIndex<Self>>>,
    ) {
        if let (Some((&id, times, false)), Some(mut index)) = (unit, index)
            && let Some(next) = times.next()
        {
            index.push(next, id, entity);
        }
    }
}

/// A unit's pulses come due at the first of their next shots, while it lives and is finished.
impl TimedProcess for PulseTimes {
    const RUNS: TimedRuns = TimedRuns::Server;
    const KEPT: TimedKept = TimedKept::BySetters;
    type Parts = (&'static Self, Has<Dead>, Has<Unfinished>);
    type Books = ();

    fn due((): &(), (times, dead, unfinished): (&Self, bool, bool)) -> Option<Tick> {
        (!dead && !unfinished).then(|| times.next()).flatten()
    }
}

impl SimComponent for PulseTimes {
    const NAME: &'static str = "combat.pulse_times";
    type Host = UnitEntity;

    // A unit's times are its type's pulses', one each, each clip's shots stay below its clip's
    // at the first rank, a spread's within its count and its next none at its count alone, a
    // defense's alone tracks and is never spent, and none is next before it started; its decode
    // keeps each tick within the limit.
    fn check(&self, world: &World, entity: Entity) -> bool {
        let pulses = world.get::<UnitType>(entity).and_then(|&unit_type| {
            world
                .get_resource::<ById<UnitType, Pulses>>()?
                .get(unit_type)
        });
        let Some(pulses) = pulses else {
            return false;
        };
        let weapons = world.get_resource::<ById<ActionId, Weapon>>();
        let holds = |(pulse, time): (&Pulse, &PulseTime)| {
            let shots = weapons
                .and_then(|weapons| weapons.get(pulse.action))
                .and_then(|weapon| weapon.clip_shots(Rank::FIRST));
            let defends = matches!(pulse.aim, PulseAim::Defense(_));
            let fired = match (pulse.spread, shots) {
                (Some(spread), _) => {
                    let count = spread.count.get();
                    time.fired <= count && time.next.is_none() == (time.fired == count)
                }
                (None, Some(shots)) => time.fired < shots.get() && time.next.is_some(),
                (None, None) => time.fired == 0 && time.next.is_some(),
            };
            let started = time.next.is_none_or(|next| time.start <= next);
            fired && defends == time.track.is_some() && started
        };
        pulses.len() == self.0.len() && pulses.iter().zip(&self.0).all(holds)
    }
}

impl Replication for PulseTimes {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
