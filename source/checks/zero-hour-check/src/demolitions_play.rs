use std::num::NonZeroU32;

use campfire_actions::ActionTarget;
use campfire_capabilities::Order;
use campfire_harness::MatchUnits;
use campfire_math::{Num, Vec3};
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_sim::{SimWorld, StableId};
use campfire_units::{Disguise, GroundPoint, Life, Units};
use campfire_values::UnitType;

use crate::failure::CheckFailure;
use crate::match_play::{self, BaseStarts, MatchPlay, PlayTools, PlayWalk};
use crate::pins::DemolitionsSteps;

/// America's Ranger, Crusader and Colonel Burton, his timed charge and its object, and GLA's
/// Terrorist, Radar Van and Bomb Truck, and its disguise.
const RANGER: &str = "americainfantryranger";
const CRUSADER: &str = "americatankcrusader";
const BURTON: &str = "americainfantrycolonelburton";
const TIMED: &str = "timed_charge_americainfantrycolonelburton";
const CHARGE: &str = "timedc4charge";
const TERRORIST: &str = "glainfantryterrorist";
const VAN: &str = "glavehicleradarvan";
const TRUCK: &str = "glavehiclebombtruck";
const DISGUISE: &str = "disguise_glavehiclebombtruck";

/// The players' slots in the play's match.
const AMERICA: u32 = 0;
const GLA: u32 = 1;

/// How far from the middle toward GLA the Terrorist and the Radar Van stand, so the approach of
/// each order at them is part of the play, and toward America the Crusader: within its reach of
/// 150 of the Bomb Truck in the middle, so it would fire at the truck undisguised, and past the
/// truck's reveal range of 100.
const TERRORIST_APART: i64 = 100;
const VAN_APART: i64 = 60;
const CRUSADER_APART: i64 = 140;

/// How far from the middle toward GLA the Bomb Truck disguises itself, its center 195 from the
/// Crusader's: within its sight of 200, so its player sees the Crusader it is ordered at, and past
/// the Crusader's reach of 150 from edge to edge, 188.6 between centers of 18 and 20.6.
const TRUCK_APART: i64 = 55;

/// How many ticks the disguised Bomb Truck stands beside the Crusader before it attacks: two of
/// the Crusader's scans.
const SPARED_TICKS: u64 = 120;

/// The demolitions play on Tournament Desert (04-capabilities/combat.md, A death action may test
/// the kind; 04-capabilities/actions.md, A timed charge is a spawn's life;
/// 04-capabilities/vision.md, A disguise is a look and a pass): player 1, America, and player 2,
/// GLA, each from its base start, ordered nothing but the play's orders. In the middle of the map,
/// GLA's Terrorist blows himself up at America's Ranger, his death's detonation killing him;
/// Colonel Burton plants a timed charge on GLA's Radar Van, which kills it as its time ends; and
/// GLA's Bomb Truck disguises itself as America's Crusader in its sight, walks to stand beside it
/// unharmed, and attacks it, its disguise ending as it nears and its blast striking the Crusader.
#[derive(Debug)]
pub(crate) struct DemolitionsPlay;

/// The slots the play orders: Burton's timed charge and the Bomb Truck's disguise.
#[derive(Debug, Clone, Copy)]
struct DemolitionsSlots {
    timed: u8,
    disguise: u8,
}

impl DemolitionsPlay {
    /// Plays the demolitions in a match of `packages` at `rate` ticks a second: its steps, or
    /// none, with each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<DemolitionsSteps> {
        let slots = DemolitionsSlots::of(&packages);
        let played = slots.and_then(|slots| {
            BaseStarts::AMERICA_GLA.play(packages, rate, tools, |play, _| Self::steps(play, slots))
        });
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, from its start's tick, ordering by `slots`.
    fn steps(
        play: &mut MatchPlay<'_>,
        slots: DemolitionsSlots,
    ) -> Result<DemolitionsSteps, CheckFailure> {
        play.step();
        let (one, two) = (play.start(1)?, play.start(2)?);
        let middle = Vec3::new(
            (one.x + two.x) / Num::int(2),
            Num::ZERO,
            (one.z + two.z) / Num::int(2),
        );
        let toward = |to: Vec3, apart| ground(middle.step_toward(to.ground(), Num::int(apart)));

        let ranger = play.first_owned(RANGER, AMERICA)?;
        let terrorist = play.nearest_owned(TERRORIST, GLA, toward(two, TERRORIST_APART))?;
        play.walk(&[
            PlayWalk {
                player_slot: AMERICA,
                unit: ranger,
                to: ground(middle),
            },
            PlayWalk {
                player_slot: GLA,
                unit: terrorist,
                to: toward(two, TERRORIST_APART),
            },
        ])?;
        let blow_up = OrdersDirective::Attack { target: ranger };
        play.order_as(GLA, &[Order::one(terrorist, blow_up)]);
        play.run_until(|play| play.dead(terrorist) && play.dead(ranger));
        let (terrorist_spent, ranger_killed) = (play.dead(terrorist), play.dead(ranger));

        let burton = play.first_owned(BURTON, AMERICA)?;
        let van = play.nearest_owned(VAN, GLA, toward(two, VAN_APART))?;
        play.walk(&[
            PlayWalk {
                player_slot: AMERICA,
                unit: burton,
                to: ground(middle),
            },
            PlayWalk {
                player_slot: GLA,
                unit: van,
                to: toward(two, VAN_APART),
            },
        ])?;
        let plant = OrdersDirective::Slot {
            slot: slots.timed,
            target: ActionTarget::Unit(van),
        };
        play.order_as(AMERICA, &[Order::one(burton, plant)]);
        let planted = play
            .run_until(|play| Self::count(play, CHARGE) > 0)
            .is_some();
        play.run_until(|play| play.dead(van));
        let van_killed = play.dead(van);

        let crusader = play.nearest_owned(CRUSADER, AMERICA, toward(one, CRUSADER_APART))?;
        let truck = play.nearest_owned(TRUCK, GLA, toward(two, TRUCK_APART))?;
        play.walk(&[
            PlayWalk {
                player_slot: AMERICA,
                unit: crusader,
                to: toward(one, CRUSADER_APART),
            },
            PlayWalk {
                player_slot: GLA,
                unit: truck,
                to: toward(two, TRUCK_APART),
            },
        ])?;
        let disguise = OrdersDirective::Slot {
            slot: slots.disguise,
            target: ActionTarget::Unit(crusader),
        };
        play.order_as(GLA, &[Order::one(truck, disguise)]);
        let disguised = play
            .run_until(|play| Self::disguised(play, truck))
            .is_some();
        play.walk(&[PlayWalk {
            player_slot: GLA,
            unit: truck,
            to: ground(middle),
        }])?;
        let whole = |play: &MatchPlay<'_>, unit| {
            play.life_of(unit)
                .is_some_and(|life| life.current() == life.max())
        };
        for _ in 0..SPARED_TICKS {
            play.step();
        }
        let spared = whole(play, truck) && Self::disguised(play, truck);
        let attack = OrdersDirective::Attack { target: crusader };
        play.order_as(GLA, &[Order::one(truck, attack)]);
        let revealed = play.run_until(|play| !Self::disguised(play, truck));
        let revealed = revealed.is_some() && !play.dead(truck);
        play.run_until(|play| play.dead(truck));
        // The blast of the truck's death lands in the pass of the tick after it
        // (04-capabilities/combat.md, Damage queued after the pass is the next tick's).
        let crusader_struck = play.run_until(|play| !whole(play, crusader)).is_some();
        Ok(DemolitionsSteps {
            terrorist_spent,
            ranger_killed,
            planted,
            van_killed,
            disguised,
            spared,
            revealed,
            crusader_struck,
        })
    }

    /// Whether `unit` holds a disguise; not once it is gone.
    fn disguised(play: &MatchPlay<'_>, unit: StableId) -> bool {
        let world = play.game();
        let entity = world.entity_of(unit);
        entity.is_some_and(|entity| world.entity(entity).contains::<Disguise>())
    }

    /// The living units of the type `name` the match holds, of any side.
    fn count(play: &MatchPlay<'_>, name: &str) -> usize {
        let world = play.game();
        let Some(typed) = Units::type_named(world, name) else {
            return 0;
        };
        let units = MatchUnits::of(world).all();
        let living = units.filter(|(_, unit)| {
            unit.get::<UnitType>() == Some(&typed)
                && unit.get::<Life>().is_none_or(|life| !life.is_empty())
        });
        living.count()
    }
}

impl DemolitionsSlots {
    /// The slots of `packages`' Burton and Bomb Truck; a failure when the mode lacks one.
    fn of(packages: &ModePackages) -> Result<Self, CheckFailure> {
        Ok(Self {
            timed: match_play::slot(packages, BURTON, TIMED)?,
            disguise: match_play::slot(packages, TRUCK, DISGUISE)?,
        })
    }
}

/// The point on the ground under `at`.
const fn ground(at: Vec3) -> GroundPoint {
    GroundPoint { x: at.x, z: at.z }
}
