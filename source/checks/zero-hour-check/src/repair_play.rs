use std::cell::Cell;
use std::num::NonZeroU32;

use campfire_capabilities::Order;
use campfire_harness::MatchUnits;
use campfire_math::Num;
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_production::{Docker, Repairer};
use campfire_sim::StableId;
use campfire_units::{GroundPoint, Life};

use crate::failure::CheckFailure;
use crate::match_play::{BaseStarts, MatchPlay, PlayTools};
use crate::pins::{RepairSteps, RepairTicks};

/// America's units and buildings the play orders and hurts.
const DOZER: &str = "americavehicledozer";
const MEDIC: &str = "americavehiclemedic";
const CRUSADER: &str = "americatankcrusader";
const RANGER: &str = "americainfantryranger";
const BARRACKS: &str = "americabarracks";
const FACTORY: &str = "americawarfactory";
const PLANT: &str = "americapowerplant";

/// America's player slot in the play's match.
const AMERICA: u32 = 0;

/// The repair play on Tournament Desert (04-capabilities/production.md, Repair is a builder's own; 04-capabilities/production.md, A dock
/// mends one unit at a time; 04-capabilities/stats.md, A heal over time is regen; 09-zero-hour.md, A play walks
/// its units out of the base starts): player 1, America, and player 2, GLA, each from its base
/// start, ordered nothing but the play's orders. America's ambulances and every dozer but the
/// last leave for the middle of the map, so no other heal or repair reaches the units the play
/// hurts. A Crusader then fires at the ground under each of them in turn, its shell's splash
/// hurting it, and stops once it is hurt: the barracks, to three quarters of its life, so the
/// last dozer, which comes round the base, repairs it whole before its regeneration would; a
/// power plant, once that dozer left too, which regenerates whole; the other Crusader, which docks
/// at the war factory until whole; a Ranger, which the barracks heals whole inside and lets out;
/// and the other Ranger, which an ambulance that comes back to it heals whole.
#[derive(Debug)]
pub(crate) struct RepairPlay;

/// The units the play orders and hurts, of America's base start: its last dozer, one its command
/// center trained, which stands at its rally in the open, its other dozers, and its ambulances,
/// the first of them first.
#[derive(Debug, Clone)]
struct RepairUnits {
    dozer: StableId,
    others: Vec<StableId>,
    medics: Vec<StableId>,
    crusaders: [StableId; 2],
    rangers: [StableId; 2],
    barracks: StableId,
    factory: StableId,
    plant: StableId,
}

impl RepairPlay {
    /// Plays the repairs and heals in a match of `packages` at `rate` ticks a second: its steps,
    /// or none, with each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<RepairSteps> {
        let played =
            BaseStarts::AMERICA_GLA.play(packages, rate, tools, |play, _| Self::steps(play));
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, from its start's tick.
    fn steps(play: &mut MatchPlay<'_>) -> Result<RepairSteps, CheckFailure> {
        play.step();
        let units = RepairUnits::of(play)?;
        let (one, two) = (play.start(1)?, play.start(2)?);
        let medic = units.medics[0];
        let middle = GroundPoint {
            x: (one.x + two.x) / Num::int(2),
            z: (one.z + two.z) / Num::int(2),
        };
        let away = OrdersDirective::Move { to: middle };
        let leave: Vec<Order> = (units.medics.iter().chain(&units.others))
            .map(|&unit| Order::one(unit, away))
            .collect();
        play.order_as(AMERICA, &leave);
        let [shooter, docker] = units.crusaders;

        let three_quarters = |life: Life| life.current() * Num::int(4) <= life.max() * Num::int(3);
        Self::hurt(play, shooter, units.barracks, three_quarters)?;
        let dozer = units.dozer;
        let held = Cell::new(false);
        let repair = OrdersDirective::Repair {
            target: units.barracks,
        };
        play.order_as(AMERICA, &[Order::one(dozer, repair)]);
        let repaired = play.step_until("the barracks' repair", |play| {
            let order = MatchUnits::of(play.game())
                .unit(dozer)
                .get::<Repairer>()
                .and_then(|repairer| repairer.order());
            held.set(held.get() || order.is_some_and(|order| order.holds));
            Self::whole(play, units.barracks)
        })?;

        play.order_as(AMERICA, &[Order::one(dozer, away)]);
        Self::hurt(play, shooter, units.plant, Self::hurt_at_all)?;
        let regenerated = play.step_until("the plant's regeneration", |play| {
            Self::whole(play, units.plant)
        })?;

        Self::hurt(play, shooter, docker, Self::hurt_at_all)?;
        let docked = Cell::new(false);
        let dock = OrdersDirective::Dock {
            target: units.factory,
        };
        play.order_as(AMERICA, &[Order::one(docker, dock)]);
        let mended = play.step_until("the Crusader's dock", |play| {
            let order = MatchUnits::of(play.game())
                .unit(docker)
                .get::<Docker>()
                .and_then(|docker| docker.order());
            docked.set(docked.get() || order.is_some_and(|order| order.docked.is_some()));
            Self::whole(play, docker)
        })?;

        let [inside, beside] = units.rangers;
        Self::hurt(play, shooter, inside, Self::hurt_at_all)?;
        let enter = OrdersDirective::Enter {
            target: units.barracks,
        };
        play.order_as(AMERICA, &[Order::one(inside, enter)]);
        let rode = Cell::new(false);
        let healed_inside = play.step_until("the Ranger's heal inside", |play| {
            rode.set(rode.get() || play.riding(inside));
            Self::whole(play, inside)
        })?;

        Self::hurt(play, shooter, beside, Self::hurt_at_all)?;
        let at = MatchUnits::of(play.game()).position(beside);
        let to = OrdersDirective::Move {
            to: GroundPoint { x: at.x, z: at.z },
        };
        play.order_as(AMERICA, &[Order::one(medic, to)]);
        let healed_beside =
            play.step_until("the Ranger's heal beside", |play| Self::whole(play, beside))?;
        Ok(RepairSteps {
            ticks: RepairTicks {
                repaired,
                regenerated,
                docked: mended,
                healed_inside,
                healed_beside,
            },
            held: held.get(),
            docked: docked.get(),
            rode: rode.get(),
        })
    }

    /// Orders `shooter` to fire at the ground under `target`, runs ticks until `target`'s life
    /// meets `enough`, then stops it.
    fn hurt(
        play: &mut MatchPlay<'_>,
        shooter: StableId,
        target: StableId,
        enough: impl Fn(Life) -> bool,
    ) -> Result<(), CheckFailure> {
        let at = MatchUnits::of(play.game()).position(target);
        let fire = OrdersDirective::AttackGround {
            at: GroundPoint { x: at.x, z: at.z },
        };
        play.order_as(AMERICA, &[Order::one(shooter, fire)]);
        play.step_until("a shot that hurts", |play| {
            play.life_of(target).is_some_and(&enough)
        })?;
        play.order_as(AMERICA, &[Order::one(shooter, OrdersDirective::Stop)]);
        Ok(())
    }

    /// Whether a unit of `life` is hurt at all.
    const fn hurt_at_all(life: Life) -> bool {
        !life.is_whole()
    }

    /// Whether `unit` stands at its whole life; false once it is gone.
    fn whole(play: &MatchPlay<'_>, unit: StableId) -> bool {
        play.life_of(unit).is_some_and(Life::is_whole)
    }
}

impl RepairUnits {
    /// The units of America's base start the play orders and hurts: its dozers, the last apart,
    /// and its ambulances, at least one of each, its first two Crusaders and Rangers, and its barracks, war factory and
    /// first power plant; a failure when its start lacks one.
    fn of(play: &MatchPlay<'_>) -> Result<Self, CheckFailure> {
        let missing = |unit| CheckFailure::NoStartUnit {
            player_slot: AMERICA,
            unit,
        };
        let two = |unit| -> Result<[StableId; 2], CheckFailure> {
            match play.owned(unit, AMERICA)?[..] {
                [one, two, ..] => Ok([one, two]),
                _ => Err(missing(unit)),
            }
        };
        let some = |unit| -> Result<Vec<StableId>, CheckFailure> {
            let owned = play.owned(unit, AMERICA)?;
            if owned.is_empty() {
                return Err(missing(unit));
            }
            Ok(owned)
        };
        let mut others = some(DOZER)?;
        let dozer = others.pop().expect("one dozer at the least");
        Ok(Self {
            dozer,
            others,
            medics: some(MEDIC)?,
            crusaders: two(CRUSADER)?,
            rangers: two(RANGER)?,
            barracks: some(BARRACKS)?[0],
            factory: some(FACTORY)?[0],
            plant: some(PLANT)?[0],
        })
    }
}
