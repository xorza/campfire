use std::cell::Cell;
use std::num::NonZeroU32;

use bevy_ecs::world::EntityRef;
use campfire_actions::{ActionTarget, AttackAim};
use campfire_capabilities::Order;
use campfire_harness::MatchUnits;
use campfire_math::{Num, Vec3};
use campfire_orders::{Guard, OrdersDirective};
use campfire_package::ModePackages;
use campfire_sim::{Position, StableId};
use campfire_stats::{Modifiers, Stats};
use campfire_units::{GroundPoint, Units};
use campfire_values::{ModifierId, PackageIndex, TagSet, UnitTags, UnitType};

use crate::failure::CheckFailure;
use crate::match_play::{self, BaseStarts, MatchPlay, PlayTools, PlayWalk, STEP_LIMIT};
use crate::pins::{PoisonStrike, SweepSteps, ToxinSteps};

/// America's Rangers, GLA's Toxin Tractor, and its Scud Launcher, the arms dealer that trains it,
/// its train, the science that lets it, its switch to its toxin warhead and the field it leaves.
const RANGER: &str = "americainfantryranger";
const TRACTOR: &str = "glavehicletoxintruck";
const SCUD: &str = "glavehiclescudlauncher";
const DEALER: &str = "glaarmsdealer";
const TRAIN: &str = "train_glavehiclescudlauncher";
const SCIENCE: &str = "science_scudlauncher";
const TO_TOXIN: &str = "switch_secondary_glavehiclescudlauncher";
const FIELD: &str = "poisonfieldmedium";
/// America's ambulance and its cleanup of an area.
const MEDIC: &str = "americavehiclemedic";
const SWEEP: &str = "power_specialabilityambulancecleanuparea";

/// The tag of a unit whose secondary weapon is locked, and the modifiers a toxin's hit and the
/// field's apply.
const LOCKED: &str = "weapon_lock_secondary";
const STREAM_POISON: &str = "poisoned_10";
const FIELD_POISON: &str = "poisoned_2";

/// The players' slots in the play's match.
const AMERICA: u32 = 0;
const GLA: u32 = 1;

/// How far from the second Ranger toward GLA the Scud aims: past the outer ring of its warhead's
/// splash, 60, and within the reach of its field's pulse, 80.
const AIM_APART: i64 = 70;
/// How far from the second Ranger toward GLA the Scud stands before it aims: past its reach of
/// 350, so it fires at nothing before it is ordered, and the Tractor, past its reach of 100.
const SCUD_APART: i64 = 500;
const TRACTOR_APART: i64 = 600;
/// How far from the first Ranger toward GLA the Tractor stands before it is ordered to spray it:
/// past its reach, so its strike starts with the play's watch.
const SPRAY_APART: i64 = 200;
/// How far from the middle toward America the ambulance waits: past its scan's 100 of the field,
/// 70 toward GLA, and within its area's sweep of 400 about it.
const MEDIC_APART: i64 = 300;
/// How far about a Tractor the play counts the units that crowd it: the room of its 2 cells and
/// more, so a Tractor hemmed in by its idle friends counts them.
const CROWD_M: i64 = 50;

/// The toxin play on Tournament Desert (09-zero-hour.md, A poison is its hit's modifier;
/// 04-capabilities/combat.md, A weapon's end may run a list; 04-capabilities/combat.md, A type
/// may fire at its place): player 1, America, and player 2, GLA, each from its base start, ordered
/// nothing but the play's orders. GLA learns the Scud Launcher's science and its arms dealer trains
/// one, while its Toxin Tractor sprays a Ranger in the middle of the map until it dies; then a
/// second Ranger stands there, and the Scud, switched to its toxin warhead, fires at the ground
/// beside it, out of its splash and within the field the warhead leaves, which kills it. Then the
/// Scud stops, and an ambulance, which waited away from the middle, sweeps the field's point and
/// cleans it (09-zero-hour.md, An ambulance cleans what its scan finds).
#[derive(Debug)]
pub(crate) struct ToxinPlay;

/// The slots the play orders: the arms dealer's train, the Scud's switch and the ambulance's
/// sweep.
#[derive(Debug, Clone, Copy)]
struct ToxinSlots {
    train: u8,
    to_toxin: u8,
    sweep: u8,
}

/// The play's units at its start: the two Rangers, the Tractor, the arms dealer and an ambulance.
#[derive(Debug, Clone, Copy)]
struct ToxinUnits {
    rangers: [StableId; 2],
    tractor: StableId,
    dealer: StableId,
    medic: StableId,
}

impl ToxinPlay {
    /// Plays the toxin in a match of `packages` at `rate` ticks a second: its steps, or none,
    /// with each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<ToxinSteps> {
        let played = ToxinSlots::of(&packages).and_then(|slots| {
            BaseStarts::AMERICA_GLA.play(packages, rate, tools, |play, _| Self::steps(play, slots))
        });
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, from its start's tick, ordering by `slots`.
    fn steps(play: &mut MatchPlay<'_>, slots: ToxinSlots) -> Result<ToxinSteps, CheckFailure> {
        play.step();
        let units = ToxinUnits::of(play)?;
        let modifier = |name| {
            Stats::modifier(play.game(), PackageIndex::MODE, name)
                .ok_or(CheckFailure::NoModifier(name))
        };
        let (stream_poison, field_poison) = (modifier(STREAM_POISON)?, modifier(FIELD_POISON)?);
        play.learn(GLA, SCIENCE)?;
        let train = OrdersDirective::Slot {
            slot: slots.train,
            target: ActionTarget::None,
        };
        play.order_as(GLA, &[Order::one(units.dealer, train)]);

        let (one, two) = (play.start(1)?, play.start(2)?);
        let middle = Vec3::new(
            (one.x + two.x) / Num::int(2),
            Num::ZERO,
            (one.z + two.z) / Num::int(2),
        );
        let toward_gla = |apart| ground(middle.step_toward(two.ground(), Num::int(apart)));
        let toward_america = ground(middle.step_toward(one.ground(), Num::int(MEDIC_APART)));
        let [first, second] = units.rangers;
        play.walk(&[
            PlayWalk {
                player_slot: AMERICA,
                unit: first,
                to: ground(middle),
            },
            PlayWalk {
                player_slot: AMERICA,
                unit: units.medic,
                to: toward_america,
            },
            PlayWalk {
                player_slot: GLA,
                unit: units.tractor,
                to: toward_gla(SPRAY_APART),
            },
        ])?;
        let spray = OrdersDirective::Attack { target: first };
        play.order_as(GLA, &[Order::one(units.tractor, spray)]);
        let stream = Self::strike(play, first, stream_poison);
        play.walk(&[PlayWalk {
            player_slot: GLA,
            unit: units.tractor,
            to: toward_gla(TRACTOR_APART),
        }])?;

        play.step_until("the Scud's train", |play| {
            play.owned(SCUD, GLA).is_ok_and(|owned| !owned.is_empty())
        })?;
        let scud = play.owned(SCUD, GLA)?[0];
        play.walk(&[
            PlayWalk {
                player_slot: AMERICA,
                unit: second,
                to: ground(middle),
            },
            PlayWalk {
                player_slot: GLA,
                unit: scud,
                to: toward_gla(SCUD_APART),
            },
        ])?;
        let to_toxin = OrdersDirective::Slot {
            slot: slots.to_toxin,
            target: ActionTarget::None,
        };
        play.order_as(GLA, &[Order::one(scud, to_toxin)]);
        play.step_until("the switch to the toxin warhead", |play| {
            Self::holds(play, scud, LOCKED)
        })?;
        let aim = OrdersDirective::AttackGround {
            at: toward_gla(AIM_APART),
        };
        play.order_as(GLA, &[Order::one(scud, aim)]);
        play.step_until("the toxin field", |play| Self::fields(play) > 0)?;
        let fields = Self::fields(play);
        let life = play.life(second).and_then(Num::to_int);
        let field = Self::strike(play, second, field_poison);
        play.order_as(GLA, &[Order::one(scud, OrdersDirective::Stop)]);
        let sweep = Self::sweep(play, units.medic, slots.sweep)?;
        Ok(ToxinSteps {
            stream,
            fields,
            life,
            field,
            sweep,
        })
    }

    /// Orders `medic` to sweep the point of the first field with its cleanup in `slot`, and runs
    /// ticks until its sweep starts and ends: whether it took a field as its target on the way, the
    /// fields it cleaned, and whether none is left.
    fn sweep(
        play: &mut MatchPlay<'_>,
        medic: StableId,
        slot: u8,
    ) -> Result<SweepSteps, CheckFailure> {
        let fields = Self::field_units(play);
        let first = *fields
            .first()
            .ok_or(CheckFailure::NoStep("the toxin field"))?;
        let at = MatchUnits::of(play.game()).position(first);
        let sweep = OrdersDirective::Slot {
            slot,
            target: ActionTarget::Point(at),
        };
        play.order_as(AMERICA, &[Order::one(medic, sweep)]);
        let sweeps = |play: &MatchPlay<'_>| {
            let units = MatchUnits::of(play.game());
            units
                .unit(medic)
                .get::<Guard>()
                .is_some_and(|guard| guard.post().is_some())
        };
        play.step_until("the ambulance's sweep", sweeps)?;
        let taken = Cell::new(false);
        play.step_until("the sweep's end", |play| {
            let target = play.progress(medic).attack_target();
            let target = target.and_then(AttackAim::unit);
            taken.set(taken.get() || target.is_some_and(|unit| fields.contains(&unit)));
            !sweeps(play)
        })?;
        let left = Self::field_units(play);
        Ok(SweepSteps {
            taken: taken.get(),
            cleaned: fields.iter().filter(|&&field| play.dead(field)).count(),
            left: left.len(),
        })
    }

    /// Runs ticks until `ranger` dies, at most `STEP_LIMIT`: whether it held `poison` on the way,
    /// and whether it died.
    fn strike(play: &mut MatchPlay<'_>, ranger: StableId, poison: ModifierId) -> PoisonStrike {
        let held = |play: &MatchPlay<'_>| {
            let units = MatchUnits::of(play.game());
            let modifiers = units.unit(ranger).get::<Modifiers>();
            modifiers.is_some_and(|modifiers| modifiers.stacked().any(|held| held == poison))
        };
        let mut poisoned = held(play);
        for _ in 0..STEP_LIMIT {
            if play.dead(ranger) {
                return PoisonStrike {
                    poisoned,
                    killed: true,
                };
            }
            play.step();
            poisoned |= held(play);
        }
        PoisonStrike {
            poisoned,
            killed: false,
        }
    }

    /// Whether `unit`, which the match holds, holds the tag `name`.
    fn holds(play: &MatchPlay<'_>, unit: StableId, name: &str) -> bool {
        let units = MatchUnits::of(play.game());
        let tags = units.unit(unit).get::<UnitTags>();
        let tags = tags.map_or(TagSet::NONE, |tags| tags.tags);
        units.tag(name).is_some_and(|tag| tags.contains(tag))
    }

    /// The count of the toxin fields the match holds.
    fn fields(play: &MatchPlay<'_>) -> usize {
        Self::field_units(play).len()
    }

    /// The toxin fields the match holds, living.
    fn field_units(play: &MatchPlay<'_>) -> Vec<StableId> {
        let world = play.game();
        let Some(field) = Units::type_named(world, FIELD) else {
            return Vec::new();
        };
        let units = MatchUnits::of(world).all();
        units
            .filter(|(_, unit)| unit.get::<UnitType>() == Some(&field))
            .map(|(id, _)| id)
            .filter(|&id| !play.dead(id))
            .collect()
    }
}

impl ToxinSlots {
    /// The slots of `packages`' arms dealer and Scud; a failure when the mode lacks one.
    fn of(packages: &ModePackages) -> Result<Self, CheckFailure> {
        Ok(Self {
            train: match_play::slot(packages, DEALER, TRAIN)?,
            to_toxin: match_play::slot(packages, SCUD, TO_TOXIN)?,
            sweep: match_play::slot(packages, MEDIC, SWEEP)?,
        })
    }
}

impl ToxinUnits {
    /// The unit of the type `unit` GLA owns that the fewest units stand within `CROWD_M` of, of
    /// those as free the first, as the base start packs some of its units in a jam of idle friends
    /// that walls them in.
    fn freest(play: &MatchPlay<'_>, unit: &'static str) -> Result<StableId, CheckFailure> {
        let units = MatchUnits::of(play.game());
        let crowd = |id: &StableId| {
            let at = units.position(*id);
            let near = |(_, other): &(StableId, EntityRef<'_>)| {
                (other.get::<Position>())
                    .is_some_and(|other| (other.get() - at).ground().length() < Num::int(CROWD_M))
            };
            units.all().filter(near).count()
        };
        let owned = play.owned(unit, GLA)?;
        (owned.into_iter().min_by_key(crowd)).ok_or(CheckFailure::NoStartUnit {
            player_slot: GLA,
            unit,
        })
    }

    /// The units of `play` at its start; a failure when a base start lacks one.
    fn of(play: &MatchPlay<'_>) -> Result<Self, CheckFailure> {
        let first = |unit, player_slot| {
            let owned = play.owned(unit, player_slot)?;
            let missing = CheckFailure::NoStartUnit { player_slot, unit };
            owned.first().copied().ok_or(missing)
        };
        let rangers = match play.owned(RANGER, AMERICA)?[..] {
            [one, two, ..] => [one, two],
            _ => {
                return Err(CheckFailure::NoStartUnit {
                    player_slot: AMERICA,
                    unit: RANGER,
                });
            }
        };
        Ok(Self {
            rangers,
            tractor: Self::freest(play, TRACTOR)?,
            dealer: first(DEALER, GLA)?,
            medic: first(MEDIC, AMERICA)?,
        })
    }
}

/// The point of the ground under `at`.
const fn ground(at: Vec3) -> GroundPoint {
    GroundPoint { x: at.x, z: at.z }
}
