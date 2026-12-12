use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::lifecycle::Remove;
use bevy_ecs::observer::On;
use bevy_ecs::query::{Has, Without};
use bevy_ecs::system::{Local, Query, Res, ResMut};
use bevy_ecs::world::World;
use campfire_actions::ShotDamage;
use campfire_common::{Tick, Ticks};
use campfire_declarations::ById;
use campfire_math::RngStream;
use campfire_sim::{
    DueIndex, DueUnit, Position, SimComponent, SimRng, StableId, TickClock, TimedKept,
    TimedProcess, TimedRuns,
};
use campfire_states::{NotSent, Replication};
use campfire_stats::UnitStats;
use campfire_units::{Acting, Dead, Due, Owner, Unfinished, UnitEntity};
use campfire_values::{ActionId, Allegiance, Rank, Team, UnitType};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::pulses::{Pulse, Pulses};
use crate::splash_shot::SplashShot;
use crate::weapon::Weapon;

/// The random stream a pulse's roll draws from, for its unit in its tick, apart from its attacks'
/// rolls, so a unit that attacks and pulses in one tick draws two.
const PULSE_STREAM: RngStream = RngStream::new("combat.pulse");

/// When each pulse of its unit's type fires next, in its type's order, and the shots it fired
/// since its clip was last full (streams-fire-and-poison.md, A type may fire at its place). It
/// comes with its unit's spawn, its first shots its delays after; its insert hook pushes its unit
/// into the index of the pulses due, a restore's too. State of the server alone.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[component(on_insert = DueIndex::<Self>::pushed)]
#[serde(transparent)]
pub struct PulseTimes(Vec<PulseTime>);

/// A pulse's next shot, and its shots since its clip was last full, 0 for a weapon of no clip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct PulseTime {
    next: Tick,
    fired: u16,
}

impl PulseTimes {
    /// The times of a unit of `pulses` that spawns at `now`: each pulse's first shot its delay
    /// later.
    pub fn start(pulses: &Pulses, now: Tick) -> Self {
        let times = pulses.iter().map(|pulse| PulseTime {
            next: now.after(pulse.delay),
            fired: 0,
        });
        Self(times.collect())
    }

    /// The tick its first pulse fires next.
    fn next(&self) -> Option<Tick> {
        self.0.iter().map(|time| time.next).min()
    }

    /// Fires each pulse of each unit due, by stable id, then each of its pulses due in its
    /// type's order: the splash of its weapon about the unit's place, as a hit of no projectile
    /// struck there, its damage for its unit's stats at the first rank with the roll it draws;
    /// the pulse is ready again a period later, its reload when the shot empties its clip, which
    /// is then full again. A unit that died, is unfinished or is out of the world leaves the
    /// index, which its life, its completion or its return pushes it into again; one of no team
    /// leaves it for good, as it acts for no allegiance.
    pub(crate) fn fire(
        (clock, rng, weapons, pulses): (
            TickClock<'_>,
            Res<'_, SimRng>,
            Res<'_, ById<ActionId, Weapon>>,
            Res<'_, ById<UnitType, Pulses>>,
        ),
        (mut index, mut splashes, mut due): (
            ResMut<'_, DueIndex<Self>>,
            ResMut<'_, Due<SplashShot>>,
            Local<'_, Vec<DueUnit>>,
        ),
        mut units: Query<
            '_,
            '_,
            (
                &Position,
                &UnitType,
                &Team,
                Option<&Owner>,
                Option<&UnitStats>,
                &mut Self,
            ),
            (Without<Dead>, Without<Unfinished>, Acting),
        >,
    ) {
        let now = clock.start();
        let hz = clock.rate().hz().get();
        due.clear();
        index.take_due(now, &mut due);
        for &DueUnit { id, entity } in &*due {
            let Ok((position, &unit_type, &team, owner, stats, mut times)) = units.get_mut(entity)
            else {
                continue;
            };
            let pulses = pulses
                .get(unit_type)
                .expect("a unit of pulse times is of a type of pulses");
            let stats = stats.map_or(&[][..], UnitStats::values);
            let allegiance = Allegiance {
                team,
                owner: owner.map(|&owner| owner.player_slot()),
            };
            let mut rolls = rng.open(PULSE_STREAM, id);
            for (Pulse { action, .. }, time) in pulses.iter().zip(&mut times.0) {
                if time.next > now {
                    continue;
                }
                let weapon = weapons.get(action).expect("a pulse's attack has a weapon");
                let rank = Rank::FIRST;
                splashes.push(SplashShot {
                    source: id,
                    allegiance,
                    damage: ShotDamage {
                        action,
                        rank,
                        amount: weapon.damage(stats, rank),
                        outer: weapon.outer_amount(stats, rank),
                        kind: weapon.kind,
                        roll: rolls.fraction(),
                    },
                    position: position.get(),
                });
                let period = weapon.period(stats, rank, Ticks::ZERO, hz);
                let ready = match weapon.clip(stats, rank) {
                    Some(clip) if time.fired + 1 >= clip.shots.get() => {
                        time.fired = 0;
                        clip.reload
                    }
                    Some(_) => {
                        time.fired += 1;
                        period
                    }
                    None => period,
                };
                time.next = now.after(ready);
            }
            let next = times.next().expect("a unit of pulse times has a pulse");
            index.push(next, id, entity);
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
        if let (Some((&id, times, false)), Some(mut index)) = (unit, index) {
            let next = times.next().expect("a unit of pulse times has a pulse");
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

    // A unit's times are its type's pulses', one each, and each clip's shots stay below its
    // clip's at the first rank; its decode keeps each tick within the limit.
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
        let holds = |(pulse, time): (Pulse, &PulseTime)| {
            let shots = weapons
                .and_then(|weapons| weapons.get(pulse.action))
                .and_then(|weapon| weapon.clip_shots(Rank::FIRST));
            shots.map_or(time.fired == 0, |shots| time.fired < shots.get())
        };
        pulses.len() == self.0.len() && pulses.iter().zip(&self.0).all(holds)
    }
}

impl Replication for PulseTimes {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
