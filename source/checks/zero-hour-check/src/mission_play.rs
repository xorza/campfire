use std::num::NonZeroU32;

use campfire_actions::ActionTarget;
use campfire_capabilities::Order;
use campfire_common::PlayerSlot;
use campfire_harness::{FixedSession, MatchUnits};
use campfire_math::{Num, Vec3};
use campfire_mode::{
    MapPlays, MatchEnd, MatchResult, MatchStage, ModeParam, ModeWorld, OptionPicks, OptionValue,
};
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_production::TrainQueue;
use campfire_sim::StableId;
use campfire_units::{GroundPoint, Life, MapRegion, RegionBook, UnitsWorld};
use campfire_values::{NameId, RegionId, UnitTags};

use crate::failure::CheckFailure;
use crate::match_play::{self, MatchPlay, PlayTools, STEP_LIMIT};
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
    person: u32,
    /// The side that holds the train depot, and the one that holds the launch facility.
    depot_foe: u32,
    facility_foe: u32,
}

/// Units the player trains until it holds `count` of their type.
#[derive(Debug, Clone, Copy)]
struct Training {
    building: &'static str,
    action: &'static str,
    unit: &'static str,
    count: usize,
}

/// An area the player's units of `types` clear of the foe's units that hold `tag`.
#[derive(Debug, Clone, Copy)]
struct Assault {
    area: &'static str,
    foe: u32,
    tag: &'static str,
    types: &'static [&'static str],
    from: AssaultFrom,
}

/// Which of its units the player sends on an assault: all of the map, or those in the area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AssaultFrom {
    Map,
    Area,
}

/// The foe nearest the assault's units, where it stands and whether they stand near it.
#[derive(Debug, Clone, Copy)]
struct NearestFoe {
    id: StableId,
    at: Vec3,
    near: bool,
}

impl MissionPlay {
    const EASY: &str = "difficulty=0";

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

    /// Plays the mission of `packages` at `rate` ticks a second: its steps, or none, with each
    /// failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<MissionSteps> {
        let easy: OptionValue = Self::EASY.parse().expect("the play's option");
        let picks = OptionPicks::named(&packages.data().options, &[easy])
            .map_err(|error| failures.push(CheckFailure::Options(error)))
            .ok()?;
        let session = FixedSession::of_map(packages)
            .rate(rate)
            .picked(picks.places());
        let played = MatchPlay::play(&session, tools, |play, packages| {
            Self::of(packages)?.steps(play, packages)
        });
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's sides among the players of the map of `packages`; a failure for a side the map
    /// lacks.
    fn of(packages: &ModePackages) -> Result<Self, CheckFailure> {
        let players = &packages.map().players;
        let slot = |at: Option<usize>, what| {
            let at = at.ok_or(CheckFailure::NoStep(what))?;
            Ok(u32::try_from(at).expect("a slot fits u32"))
        };
        let named = |name| slot(players.iter().position(|player| player.name == name), name);
        let person = (players.iter()).position(|player| player.plays == MapPlays::Person);
        Ok(Self {
            person: slot(person, "the person's side")?,
            depot_foe: named("GLA_Forces")?,
            facility_foe: named("GLA_Forces_LF")?,
        })
    }

    fn steps(
        &self,
        play: &mut MatchPlay<'_>,
        packages: &ModePackages,
    ) -> Result<MissionSteps, CheckFailure> {
        play.step();
        play.step_until("the player's input", |play| !Self::input_held(play))?;
        let given_ms = Self::ms(play);

        self.train(play, packages)?;
        let depot = Assault {
            area: "Train_Depot_Area",
            foe: self.depot_foe,
            tag: "selectable",
            types: &TANKS,
            from: AssaultFrom::Map,
        };
        self.take(play, packages, depot)?;
        let depot_ms = Self::ms(play);

        let cars = [play.map_unit("TrainCar1")?, play.map_unit("TrainCar2")?];
        self.board(play, cars)?;
        let boarded_ms = Self::ms(play);
        play.step_until("the train's scene", Self::input_held)?;
        play.step_until("the train's arrival", |play| !Self::input_held(play))?;
        let arrived_ms = Self::ms(play);
        play.step_until("the train's riders out", |play| {
            cars.iter().all(|&car| play.riders(car).is_empty())
        })?;

        let facility = Assault {
            area: "Launch_Facility_Area",
            foe: self.facility_foe,
            tag: "structure",
            types: &INFANTRY,
            from: AssaultFrom::Area,
        };
        self.take(play, packages, facility)?;
        let facility_ms = Self::ms(play);

        let team = play.game().team_of(PlayerSlot::new(self.person));
        let won = team.map(MatchResult::Won);
        play.step_until("the mission's end", |play| {
            play.game().match_end().is_some()
        })?;
        if play.game().match_end().map(MatchEnd::result) != won {
            return Err(CheckFailure::NoStep("the player's victory"));
        }
        Ok(MissionSteps {
            given_ms,
            depot_ms,
            boarded_ms,
            arrived_ms,
            facility_ms,
            won_ms: Self::ms(play),
        })
    }

    fn ms(play: &MatchPlay<'_>) -> u64 {
        play.tick().get() * 1000 / HZ
    }

    fn input_held(play: &MatchPlay<'_>) -> bool {
        let world = play.game();
        let stage = (world.match_entity()).and_then(|entity| world.get::<MatchStage>(entity));
        stage.expect("a match has its stage").input_held
    }

    /// Trains the army, one unit in each building at a time.
    fn train(&self, play: &mut MatchPlay<'_>, packages: &ModePackages) -> Result<(), CheckFailure> {
        for _ in 0..STEP_LIMIT {
            let mut whole = true;
            let mut asked: Vec<StableId> = Vec::new();
            for training in Self::TRAININGS {
                if play.owned(training.unit, self.person)?.len() >= training.count {
                    continue;
                }
                whole = false;
                let building = play.first_owned(training.building, self.person)?;
                let units = MatchUnits::of(play.game());
                let queue = units.unit(building).get::<TrainQueue>();
                let idle = queue.is_none_or(|queue| queue.entries().is_empty());
                if idle && !asked.contains(&building) {
                    asked.push(building);
                    let train = OrdersDirective::Slot {
                        slot: match_play::slot(packages, training.building, training.action)?,
                        target: ActionTarget::None,
                    };
                    play.order_as(self.person, &[Order::one(building, train)]);
                }
            }
            if whole {
                return Ok(());
            }
            play.step();
        }
        Err(CheckFailure::NoStep("the army's training"))
    }

    /// Takes `assault`'s area: its units attack the foe nearest them, one after another, until the
    /// area holds none.
    fn take(
        &self,
        play: &mut MatchPlay<'_>,
        packages: &ModePackages,
        assault: Assault,
    ) -> Result<(), CheckFailure> {
        const LOOK: u64 = HZ * 2;
        const ORDER_AGAIN: u64 = HZ * 10;
        const LIMIT: u64 = HZ * 60 * 12;
        let region = Self::region(play, packages, assault.area)?;
        let mut last = None;
        for tick in 0..LIMIT {
            if tick % LOOK == 0 {
                let foes = Self::foes(play, &region, assault);
                if foes.is_empty() {
                    return Ok(());
                }
                let mut army = self.army(play, assault.types)?;
                if assault.from == AssaultFrom::Area {
                    let units = MatchUnits::of(play.game());
                    army.retain(|&unit| region.contains(units.position(unit)));
                }
                if let Some(foe) = Self::nearest(play, &army, &foes)
                    && (last != Some((foe.id, foe.near)) || tick % ORDER_AGAIN == 0)
                {
                    last = Some((foe.id, foe.near));
                    let to = GroundPoint {
                        x: foe.at.x,
                        z: foe.at.z,
                    };
                    let directive = if foe.near {
                        OrdersDirective::Attack { target: foe.id }
                    } else {
                        OrdersDirective::AttackMove { to }
                    };
                    self.order(play, &army, directive);
                }
            }
            play.step();
        }
        Err(CheckFailure::NoStep(assault.area))
    }

    /// Fills each of `cars` with infantry, the first of it the first car's, ordered again for one
    /// a fight on the way turned off.
    fn board(&self, play: &mut MatchPlay<'_>, cars: [StableId; 2]) -> Result<(), CheckFailure> {
        const ORDER_AGAIN: u64 = HZ * 5;
        let riders = self.army(play, &INFANTRY)?;
        for tick in 0..STEP_LIMIT {
            if cars.map(|car| play.riders(car).len()) == [Self::CAR_RIDERS; 2] {
                return Ok(());
            }
            if tick % ORDER_AGAIN == 0 {
                for (&car, group) in cars.iter().zip(riders.chunks(Self::CAR_RIDERS)) {
                    let out = (group.iter().copied())
                        .filter(|&unit| !play.dead(unit) && !play.riding(unit))
                        .collect::<Vec<_>>();
                    self.order(play, &out, OrdersDirective::Enter { target: car });
                }
            }
            play.step();
        }
        Err(CheckFailure::NoStep("the train's boarding"))
    }

    /// Orders each of `units` on its own, as a group spread over the map would keep its offsets
    /// at its goal.
    fn order(&self, play: &mut MatchPlay<'_>, units: &[StableId], directive: OrdersDirective) {
        let orders: Vec<Order> = (units.iter())
            .map(|&unit| Order::one(unit, directive))
            .collect();
        play.order_as(self.person, &orders);
    }

    /// The player's living units of `types` that ride nothing.
    fn army(
        &self,
        play: &MatchPlay<'_>,
        types: &[&'static str],
    ) -> Result<Vec<StableId>, CheckFailure> {
        let mut army = Vec::new();
        for name in types {
            army.extend(play.owned(name, self.person)?);
        }
        army.retain(|&unit| !play.riding(unit));
        Ok(army)
    }

    /// The living units of `assault`'s foe that hold its tag and stand in `region`.
    fn foes(play: &MatchPlay<'_>, region: &MapRegion, assault: Assault) -> Vec<StableId> {
        let units = MatchUnits::of(play.game());
        let tag = units.tag(assault.tag).expect("a tag of the mode");
        (units.all())
            .filter(|(_, unit)| {
                MatchUnits::owned_by(unit, assault.foe)
                    && (unit.get::<UnitTags>()).is_some_and(|tags| tags.tags.contains(tag))
                    && unit.get::<Life>().is_none_or(|life| !life.is_empty())
            })
            .map(|(id, _)| id)
            .filter(|&id| region.contains(units.position(id)))
            .collect()
    }

    /// The one of `foes` nearest any of `army`, the first of those as near; none of no army.
    fn nearest(play: &MatchPlay<'_>, army: &[StableId], foes: &[StableId]) -> Option<NearestFoe> {
        const NEAR: Num = Num::int(150);
        let units = MatchUnits::of(play.game());
        let nearest = foes.iter().filter_map(|&id| {
            let at = units.position(id);
            let off = |&unit: &StableId| units.position(unit).ground_offset(at).length();
            Some((army.iter().map(off).min()?, id, at))
        });
        let (off, id, at) = nearest.min_by_key(|&(off, id, _)| (off, id))?;
        Some(NearestFoe {
            id,
            at,
            near: off < NEAR,
        })
    }

    /// The region of the map's area `area`, the first its scripts name so; a failure for an area
    /// the map lacks.
    fn region(
        play: &MatchPlay<'_>,
        packages: &ModePackages,
        area: &'static str,
    ) -> Result<MapRegion, CheckFailure> {
        let mut regions = (packages.map().markers.iter()).filter(|marker| marker.region.is_some());
        let at = regions.position(|marker| {
            let name = (marker.params.iter()).find(|(param, _)| param.as_str() == "name");
            matches!(name, Some((_, ModeParam::Text(name))) if name == area)
        });
        let region = at.map(RegionId::at);
        let region = region.and_then(|id| play.game().resource::<RegionBook>().get(id));
        region.cloned().ok_or(CheckFailure::NoStep(area))
    }
}
