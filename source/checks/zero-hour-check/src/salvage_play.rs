use std::num::NonZeroU32;

use campfire_capabilities::Order;
use campfire_common::Tick;
use campfire_harness::MatchUnits;
use campfire_math::{Num, Vec3};
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_sim::{SimWorld, StableId};
use campfire_units::{GroundPoint, Owner, Units};
use campfire_values::UnitType;

use crate::failure::CheckFailure;
use crate::match_play::{self, BaseStarts, MatchPlay, PlayTools, PlayWalk};
use crate::pins::{SalvageSteps, TechnicalWeapon};

/// GLA's unit the play orders, its weapons, and the crate its kills drop.
const TECHNICAL: &str = "glavehicletechnical";
const MACHINE_GUN: &str = "weapon_technicalmachinegunweapon_if_nc1_nc2_clear";
const CANNON: &str = "weapon_technicalcannonweapon_if_c1_clear";
const ROCKETS: &str = "weapon_technicalrpgweapon_if_c2_clear";
const SALVAGE_CRATE: &str = "salvagecrate";

/// America's unarmed vehicle the Technical kills.
const AMBULANCE: &str = "americavehiclemedic";

/// The players' slots in the play's match.
const AMERICA: u32 = 0;
const GLA: u32 = 1;

/// How far from the Technical the play fires at the ground, within each of its weapons' reach,
/// and how far from the middle of the map each ambulance waits, within the Technical's sight.
const AIM: i64 = 50;
const APART: i64 = 100;

/// The salvage play on Tournament Desert (09-zero-hour.md, A crate template is a death action;
/// 09-zero-hour.md, A crate object is a pickup; 09-zero-hour.md, The salvage crate is a list):
/// player 1, America, and player 2, GLA, each from its base start, ordered nothing but the play's
/// orders. GLA's first Technical walks to the middle of the map and fires at the ground; America's
/// first ambulance, unarmed, walks beside it, and the Technical kills it, drives over the crate it
/// drops and fires; then America's second ambulance comes, and the Technical kills it, drives over
/// its crate and fires again.
#[derive(Debug)]
pub(crate) struct SalvagePlay;

/// The Technical's weapon slots, of the mode's type, by which the play tells the one that fired.
#[derive(Debug, Clone, Copy)]
struct TechnicalSlots {
    machine_gun: u8,
    cannon: u8,
    rockets: u8,
}

/// What one salvage measured: whether its crate stood where its ambulance died, of no player, and
/// the weapon the Technical fired once it took the crate.
#[derive(Debug, Clone, Copy)]
struct Salvaged {
    dropped: bool,
    fired: Option<TechnicalWeapon>,
}

impl SalvagePlay {
    /// Plays the salvages in a match of `packages` at `rate` ticks a second: its steps, or none,
    /// with each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<SalvageSteps> {
        let played = TechnicalSlots::of(&packages).and_then(|slots| {
            BaseStarts::AMERICA_GLA.play(packages, rate, tools, |play, _| Self::steps(play, slots))
        });
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, from its start's tick, of the Technical's slots `slots`.
    fn steps(
        play: &mut MatchPlay<'_>,
        slots: TechnicalSlots,
    ) -> Result<SalvageSteps, CheckFailure> {
        play.step();
        let nth = |play: &MatchPlay<'_>, unit, player_slot, nth: usize| {
            let owned = play.owned(unit, player_slot)?;
            (owned.get(nth).copied()).ok_or(CheckFailure::NoStartUnit { player_slot, unit })
        };
        let technical = nth(play, TECHNICAL, GLA, 0)?;
        let ambulances = [
            nth(play, AMBULANCE, AMERICA, 0)?,
            nth(play, AMBULANCE, AMERICA, 1)?,
        ];
        let (one, two) = (play.start(1)?, play.start(2)?);
        let middle = GroundPoint {
            x: (one.x + two.x) / Num::int(2),
            z: (one.z + two.z) / Num::int(2),
        };
        play.walk(&[PlayWalk {
            player_slot: GLA,
            unit: technical,
            to: middle,
        }])?;
        let before = Self::fired(play, technical, slots)?;
        let cannon = Self::salvage(play, technical, ambulances[0], middle, slots)?;
        let rockets = Self::salvage(play, technical, ambulances[1], middle, slots)?;
        Ok(SalvageSteps {
            dropped: [cannon.dropped, rockets.dropped],
            fired: [before, cannon.fired, rockets.fired],
        })
    }

    /// Walks `ambulance` beside `middle`, where `technical` stands, then orders the Technical to
    /// kill it, to drive over its crate and to fire, of `slots`.
    fn salvage(
        play: &mut MatchPlay<'_>,
        technical: StableId,
        ambulance: StableId,
        middle: GroundPoint,
        slots: TechnicalSlots,
    ) -> Result<Salvaged, CheckFailure> {
        let beside = GroundPoint {
            x: middle.x,
            z: middle.z + Num::int(APART),
        };
        play.walk(&[PlayWalk {
            player_slot: AMERICA,
            unit: ambulance,
            to: beside,
        }])?;
        let died_at = MatchUnits::of(play.game()).position(ambulance);
        let attack = OrdersDirective::Attack { target: ambulance };
        play.order_as(GLA, &[Order::one(technical, attack)]);
        play.step_until("the ambulance's death", |play| play.dead(ambulance))?;
        play.step_until("its crate", |play| Self::crate_of(play).is_some())?;
        let salvage_crate = Self::crate_of(play).expect("a crate stands");
        let units = MatchUnits::of(play.game());
        let at = units.position(salvage_crate);
        let unowned = units.unit(salvage_crate).get::<Owner>().is_none();
        let dropped = unowned && at.x == died_at.x && at.z == died_at.z;
        let to = GroundPoint { x: at.x, z: at.z };
        play.order_as(GLA, &[Order::one(technical, OrdersDirective::Move { to })]);
        play.step_until("the crate's pickup", |play| {
            play.game().entity_of(salvage_crate).is_none()
        })?;
        play.order_as(GLA, &[Order::one(technical, OrdersDirective::Stop)]);
        let fired = Self::fired(play, technical, slots)?;
        Ok(Salvaged { dropped, fired })
    }

    /// The first salvage crate of the match, if one stands.
    fn crate_of(play: &MatchPlay<'_>) -> Option<StableId> {
        let world = play.game();
        let salvage_crate = Units::type_named(world, SALVAGE_CRATE)?;
        let mut all = MatchUnits::of(world).all();
        all.find(|(_, unit)| unit.get::<UnitType>() == Some(&salvage_crate))
            .map(|(id, _)| id)
    }

    /// The weapon of GLA's Technical `technical`, of `slots`, that fires first at the ground beside
    /// it once ordered, which it then stops; none for a slot of none of them.
    fn fired(
        play: &mut MatchPlay<'_>,
        technical: StableId,
        slots: TechnicalSlots,
    ) -> Result<Option<TechnicalWeapon>, CheckFailure> {
        let before = Self::ready(play, technical);
        let at: Vec3 = MatchUnits::of(play.game()).position(technical);
        let aim = OrdersDirective::AttackGround {
            at: GroundPoint {
                x: at.x + Num::int(AIM),
                z: at.z,
            },
        };
        play.order_as(GLA, &[Order::one(technical, aim)]);
        play.step_until("the Technical's shot", |play| {
            Self::ready(play, technical) != before
        })?;
        let after = Self::ready(play, technical);
        let slot = after.iter().zip(&before).position(|(now, was)| now != was);
        play.order_as(GLA, &[Order::one(technical, OrdersDirective::Stop)]);
        Ok(slot.and_then(|slot| {
            let slot = u8::try_from(slot).expect("a unit's slots fit a u8");
            [
                (slots.machine_gun, TechnicalWeapon::MachineGun),
                (slots.cannon, TechnicalWeapon::Cannon),
                (slots.rockets, TechnicalWeapon::Rockets),
            ]
            .into_iter()
            .find_map(|(held, weapon)| (held == slot).then_some(weapon))
        }))
    }

    /// The ticks each slot of `unit` is ready again at.
    fn ready(play: &MatchPlay<'_>, unit: StableId) -> Vec<Tick> {
        play.times(unit).iter().map(|time| time.ready_at).collect()
    }
}

impl TechnicalSlots {
    /// The Technical's weapon slots in `packages`; a failure when the mode lacks one.
    fn of(packages: &ModePackages) -> Result<Self, CheckFailure> {
        let weapon = |name| match_play::slot_in(packages, TECHNICAL, "weapon", name);
        Ok(Self {
            machine_gun: weapon(MACHINE_GUN)?,
            cannon: weapon(CANNON)?,
            rockets: weapon(ROCKETS)?,
        })
    }
}
