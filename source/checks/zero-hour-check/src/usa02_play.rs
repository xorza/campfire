use std::num::NonZeroU32;

use campfire_capabilities::Order;
use campfire_harness::MatchUnits;
use campfire_math::Num;
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_production::Site;
use campfire_units::{BuildTarget, GroundPoint};

use crate::clearing::{Assault, AssaultFrom, AssaultGround, Clearing};
use crate::failure::CheckFailure;
use crate::match_play::{self, MatchPlay, PlayTools, STEP_LIMIT};
use crate::mission_tools::{MissionTools, Training};
use crate::pins::{HZ, MissionSteps};

const DOZER: &str = "americavehicledozer";
const RANGER: &str = "americainfantryranger";
const CRUSADER: &str = "americatankcrusader";
const BARRACKS: &str = "americabarracks";
const FACTORY: &str = "americawarfactory";

/// The person's fighters, of those the map places, those the scripts send and those it trains.
const ARMY: [&str; 9] = [
    RANGER,
    "americainfantrymissiledefender",
    "americainfantrypathfinder",
    "americainfantrycolonelburton",
    "mission_americavehiclesentrydrone",
    "americavehiclesentrydrone",
    "americavehiclehumvee",
    CRUSADER,
    "americatankpaladin",
];

/// The convoy's road from the lot to the warehouse, the points the army clears in turn.
const ROAD: [[i32; 2]; 6] = [
    [735, -1482],
    [1130, -1802],
    [1336, -1886],
    [1636, -1992],
    [2028, -2162],
    [2119, -2175],
];

/// A building the person's dozer places, at a point and an angle of its base.
#[derive(Debug, Clone, Copy)]
struct Building {
    unit: &'static str,
    action: &'static str,
    at: [i32; 3],
}

/// The play on the USA's second mission, at its easy level, ordered as its player would: once
/// the intro gives it the input, its army clears the convoy's road to the warehouse, point by
/// point, of the fighters of each GLA side; once a truck reaches the warehouse, the dozers the
/// scripts send build a base, which trains an army, and the army destroys the buildings of the
/// GLA side that attacks, until the scripts give the person the victory (campaign.md, A mission
/// ends by its scripts).
#[derive(Debug)]
pub(crate) struct Usa02Play {
    tools: MissionTools,
    /// The GLA sides on the road, and the one whose base the person destroys.
    road_foes: [u32; 3],
    base_foe: [u32; 1],
}

impl Usa02Play {
    /// The longest the army takes to clear a point, and the base.
    const CLEAR_LIMIT: u64 = HZ * 60 * 6;
    const BASE_LIMIT: u64 = HZ * 60 * 30;

    /// Where the person's base stands, which its army comes back to and keeps, and how far round.
    const HOME: [i32; 2] = [700, -1300];
    const HOME_RADIUS: i32 = 700;

    /// The ground that holds the attackers' base in the south, whole.
    const ATTACKERS: [i32; 2] = [1750, -1750];
    const ATTACKERS_RADIUS: i32 = 2500;

    /// The radius round each point of the road the army clears.
    const ROAD_RADIUS: i32 = 300;

    const BASE: [Building; 4] = [
        Building {
            unit: "americapowerplant",
            action: "build_americapowerplant",
            at: [820, -1250, 0],
        },
        Building {
            unit: "americasupplycenter",
            action: "build_americasupplycenter",
            at: [880, -1380, 0],
        },
        Building {
            unit: BARRACKS,
            action: "build_americabarracks",
            at: [760, -1150, 0],
        },
        Building {
            unit: FACTORY,
            action: "build_americawarfactory",
            at: [960, -1180, 0],
        },
    ];

    const TRAININGS: [Training; 2] = [
        Training {
            building: FACTORY,
            action: "train_americatankcrusader",
            unit: CRUSADER,
            count: 10,
        },
        Training {
            building: BARRACKS,
            action: "train_americainfantryranger",
            unit: RANGER,
            count: 16,
        },
    ];

    /// Plays the mission of `packages` at `rate` ticks a second: its steps, or none, with each
    /// failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<MissionSteps> {
        MissionTools::run(packages, rate, tools, failures, |play, packages| {
            Self::of(packages)?.steps(play, packages)
        })
    }

    fn of(packages: &ModePackages) -> Result<Self, CheckFailure> {
        let attackers = MissionTools::side(packages, "GLA_attackers")?;
        Ok(Self {
            tools: MissionTools::of(packages)?,
            road_foes: [
                MissionTools::side(packages, "GLA")?,
                MissionTools::side(packages, "GLA_defenders")?,
                attackers,
            ],
            base_foe: [attackers],
        })
    }

    fn steps(
        &self,
        play: &mut MatchPlay<'_>,
        packages: &ModePackages,
    ) -> Result<MissionSteps, CheckFailure> {
        let mut steps = MissionSteps::default();
        play.step();
        play.step_until("the player's input", |play| !MissionTools::input_held(play))?;
        MissionTools::mark(play, &mut steps, "given");
        for at in ROAD {
            let point = Assault {
                ground: AssaultGround::Circle {
                    at,
                    radius: Self::ROAD_RADIUS,
                },
                foes: &self.road_foes,
                tag: "can_attack",
                spares: &[],
                types: &ARMY,
                from: AssaultFrom::Map,
            };
            Clearing::new(self.tools, play, packages, point)?.clear(play, Self::CLEAR_LIMIT)?;
        }
        MissionTools::mark(play, &mut steps, "road");
        let drop = MissionTools::region(play, packages, "USA Drop Zone")?;
        let guard = Assault {
            ground: AssaultGround::Circle {
                at: Self::HOME,
                radius: Self::HOME_RADIUS,
            },
            foes: &self.road_foes,
            tag: "can_attack",
            spares: &[],
            types: &ARMY,
            from: AssaultFrom::Map,
        };
        let mut guard = Clearing::new(self.tools, play, packages, guard)?;
        let home = OrdersDirective::AttackMove {
            to: GroundPoint {
                x: Num::int(Self::HOME[0].into()),
                z: Num::int(Self::HOME[1].into()),
            },
        };
        let army = self.tools.army(play, &ARMY)?;
        self.tools.order(play, &army, home);
        let landed = guard.hold(play, Self::BASE_LIMIT, |play| {
            let units = MatchUnits::of(play.game());
            play.owned(DOZER, self.tools.person).is_ok_and(|dozers| {
                dozers
                    .iter()
                    .any(|&dozer| !play.riding(dozer) && drop.contains(units.position(dozer)))
            })
        })?;
        if !landed {
            return Err(CheckFailure::NoStep("the dozers"));
        }
        MissionTools::mark(play, &mut steps, "dozers");
        for building in Self::BASE {
            self.build(play, packages, &mut guard, building)?;
        }
        MissionTools::mark(play, &mut steps, "base");
        self.tools.train(play, packages, &Self::TRAININGS)?;
        let base = Assault {
            ground: AssaultGround::Circle {
                at: Self::ATTACKERS,
                radius: Self::ATTACKERS_RADIUS,
            },
            foes: &self.base_foe,
            tag: "structure",
            spares: &[],
            types: &ARMY,
            from: AssaultFrom::Map,
        };
        Clearing::new(self.tools, play, packages, base)?.clear(play, Self::BASE_LIMIT)?;
        MissionTools::mark(play, &mut steps, "attackers");
        self.tools.win(play, steps)
    }

    /// Orders the person's first dozer to place `building`, then runs ticks until it stands
    /// whole.
    fn build(
        &self,
        play: &mut MatchPlay<'_>,
        packages: &ModePackages,
        guard: &mut Clearing<'_>,
        building: Building,
    ) -> Result<(), CheckFailure> {
        let person = self.tools.person;
        let dozer = play.first_owned(DOZER, person)?;
        let [x, z, angle] = building.at.map(|value| Num::int(value.into()));
        let build = OrdersDirective::Build {
            slot: match_play::slot(packages, DOZER, building.action)?,
            target: BuildTarget::Point {
                at: GroundPoint { x, z },
                angle,
            },
        };
        play.order_as(person, &[Order::one(dozer, build)]);
        for _ in 0..STEP_LIMIT {
            guard.look(play)?;
            play.step();
            let built = play.owned(building.unit, person)?;
            let units = MatchUnits::of(play.game());
            if built
                .iter()
                .any(|&unit| !units.unit(unit).contains::<Site>())
            {
                return Ok(());
            }
        }
        Err(CheckFailure::ProductionStep(build))
    }
}
