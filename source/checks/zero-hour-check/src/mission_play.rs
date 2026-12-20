use std::num::NonZeroU32;

use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_sim::StableId;

use crate::clearing::{Assault, AssaultFrom, AssaultGround, Clearing};
use crate::failure::CheckFailure;
use crate::match_play::{MatchPlay, PlayTools, STEP_LIMIT};
use crate::mission_tools::{MissionTools, Training};
use crate::pins::{HZ, MissionSteps};

const FACTORY: &str = "americawarfactory";
const BARRACKS: &str = "americabarracks";
const CRUSADER: &str = "americatankcrusader";
const RANGER: &str = "americainfantryranger";
const DEFENDER: &str = "americainfantrymissiledefender";

/// The types of the army the player leads, of those the map places and those it trains.
const TANKS: [&str; 3] = [CRUSADER, "americatankpaladin", "americavehiclehumvee"];
const INFANTRY: [&str; 2] = [RANGER, DEFENDER];

/// The mission play on the USA's first mission, at its easy level, ordered as its player would:
/// it trains an army once the intro gives it the input, takes the train depot with its tanks,
/// boards the train, whose scene carries its infantry to the launch facility, and takes the
/// facility's buildings there, with the paratroopers the scripts send after them, until the
/// scripts give it the victory (campaign.md, A mission ends by its scripts).
#[derive(Debug)]
pub(crate) struct MissionPlay {
    tools: MissionTools,
    /// The side that holds the train depot, and the one that holds the launch facility.
    depot_foe: [u32; 1],
    facility_foe: [u32; 1],
}

impl MissionPlay {
    const TRAININGS: [Training; 3] = [
        Training {
            building: FACTORY,
            action: "train_americatankcrusader",
            unit: CRUSADER,
            count: 12,
        },
        Training {
            building: BARRACKS,
            action: "train_americainfantryranger",
            unit: RANGER,
            count: 12,
        },
        Training {
            building: BARRACKS,
            action: "train_americainfantrymissiledefender",
            unit: DEFENDER,
            count: 10,
        },
    ];

    /// The riders the scripts want in each car before the train leaves.
    const CAR_RIDERS: usize = 8;

    /// The longest an assault takes.
    const ASSAULT_LIMIT: u64 = HZ * 60 * 12;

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

    /// The play's sides among the players of the map of `packages`; a failure for a side the map
    /// lacks.
    fn of(packages: &ModePackages) -> Result<Self, CheckFailure> {
        Ok(Self {
            tools: MissionTools::of(packages)?,
            depot_foe: [MissionTools::side(packages, "GLA_Forces")?],
            facility_foe: [MissionTools::side(packages, "GLA_Forces_LF")?],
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

        self.tools.train(play, packages, &Self::TRAININGS)?;
        let depot = Assault {
            ground: AssaultGround::Area("Train_Depot_Area"),
            foes: &self.depot_foe,
            tag: "selectable",
            spares: &[],
            types: &TANKS,
            from: AssaultFrom::Map,
        };
        Clearing::new(self.tools, play, packages, depot)?.clear(play, Self::ASSAULT_LIMIT)?;
        MissionTools::mark(play, &mut steps, "depot");

        let cars = [play.map_unit("TrainCar1")?, play.map_unit("TrainCar2")?];
        self.board(play, cars)?;
        MissionTools::mark(play, &mut steps, "boarded");
        play.step_until("the train's scene", MissionTools::input_held)?;
        play.step_until("the train's arrival", |play| {
            !MissionTools::input_held(play)
        })?;
        MissionTools::mark(play, &mut steps, "arrived");
        play.step_until("the train's riders out", |play| {
            cars.iter().all(|&car| play.riders(car).is_empty())
        })?;

        let facility = Assault {
            ground: AssaultGround::Area("Launch_Facility_Area"),
            foes: &self.facility_foe,
            tag: "structure",
            spares: &[],
            types: &INFANTRY,
            from: AssaultFrom::Ground,
        };
        Clearing::new(self.tools, play, packages, facility)?.clear(play, Self::ASSAULT_LIMIT)?;
        MissionTools::mark(play, &mut steps, "facility");
        self.tools.win(play, steps)
    }

    /// Fills each of `cars` with infantry, the first of it the first car's, ordered again for one
    /// a fight on the way turned off.
    fn board(&self, play: &mut MatchPlay<'_>, cars: [StableId; 2]) -> Result<(), CheckFailure> {
        const ORDER_AGAIN: u64 = HZ * 5;
        let riders = self.tools.army(play, &INFANTRY)?;
        for tick in 0..STEP_LIMIT {
            if cars.map(|car| play.riders(car).len()) == [Self::CAR_RIDERS; 2] {
                return Ok(());
            }
            if tick % ORDER_AGAIN == 0 {
                for (&car, group) in cars.iter().zip(riders.chunks(Self::CAR_RIDERS)) {
                    let out = (group.iter().copied())
                        .filter(|&unit| !play.dead(unit) && !play.riding(unit))
                        .collect::<Vec<_>>();
                    self.tools
                        .order(play, &out, OrdersDirective::Enter { target: car });
                }
            }
            play.step();
        }
        Err(CheckFailure::NoStep("the train's boarding"))
    }
}
