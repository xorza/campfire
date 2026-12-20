use std::num::NonZeroU32;

use campfire_actions::ActionTarget;
use campfire_capabilities::Order;
use campfire_harness::MatchUnits;
use campfire_math::{Num, Vec3};
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_sim::StableId;
use campfire_units::{GroundPoint, PlayArea, Units};
use campfire_values::UnitType;

use crate::clearing::{Assault, AssaultFrom, AssaultGround, Clearing};
use crate::failure::CheckFailure;
use crate::match_play::{self, MatchPlay, PlayTools};
use crate::mission_tools::MissionTools;
use crate::pins::{HZ, MissionSteps};

const BURTON: &str = "americainfantrycolonelburton";

/// The fighters the map gives the person with Burton, who clear the first camp with him.
const SQUAD: [&str; 3] = [
    BURTON,
    "americainfantrypathfinder",
    "americavehiclesentrydrone",
];

/// The squad but Burton, who keep the camp while he sets his charges, which no order of theirs
/// cuts.
const GUARDS: [&str; 2] = ["americainfantrypathfinder", "americavehiclesentrydrone"];

/// The charge Burton sets on a building, whose fuse he walks off.
const TIMED_CHARGE: &str = "timedc4charge";

/// The infantry that crews the second camp's vehicles.
const INFANTRY: [&str; 3] = [
    "americainfantrypathfinder",
    "americainfantryranger",
    "americainfantrymissiledefender",
];

/// The vehicles the second camp holds unmanned.
const VEHICLES: [&str; 2] = ["americatankpaladin", "americatankmicrowave"];

/// The person's fighters but Burton: the squad's, those the prisoners bring and those it crews.
const ARMY: [&str; 6] = [
    "americainfantrypathfinder",
    "americavehiclesentrydrone",
    "americainfantryranger",
    "americainfantrymissiledefender",
    "americatankpaladin",
    "americatankmicrowave",
];

/// The buildings of the first camp, which Burton's charges destroy to free its prisoners: the
/// tunnel first, which detects him while he sets a charge near it, then the rest unseen.
const CAMP_BUILDINGS: [&str; 3] = [
    "POW Camp 01 Tunnel",
    "POW Camp 01 Stinger",
    "POW Camp 01 Barracks",
];

/// Burton's way from the first camp to the mountain's foot, through the village and the second
/// camp: at each point the army clears the fighters round it, then the detectors, then Burton walks
/// to the point beside it, hidden from the rest.
const ROUTE: [([i32; 2], [i32; 2]); 7] = [
    ([1550, -1120], [1500, -1130]),
    ([1800, -1100], [1780, -1060]),
    ([1930, -1300], [1930, -1280]),
    ([1750, -1600], [1760, -1560]),
    ([1600, -1840], [1640, -1800]),
    ([1450, -2050], [1480, -2020]),
    ([1400, -2300], [1420, -2280]),
];

/// The play on the USA's third mission, at its easy level, ordered as its player would, with the
/// units the map gives the person on its ground alone, as its base stands past every border the
/// mission switches to, where a player of the original neither sees nor reaches it: once the
/// intro gives it the input, Burton's squad clears the first camp and his charges destroy its
/// buildings, which frees its prisoners and opens the border; then the army clears the fighters
/// and the detectors on Burton's way while he walks it hidden, its infantry crews the second camp's
/// vehicles, which storm the stinger site at the mountain's foot, and Burton walks up the mountain,
/// where the scripts give the person the victory (campaign.md, A mission ends by its scripts).
#[derive(Debug)]
pub(crate) struct Usa03Play {
    tools: MissionTools,
    /// The GLA sides that fight the person.
    foes: [u32; 4],
}

impl Usa03Play {
    /// The longest the squad takes to clear the first camp, Burton to destroy a building of it,
    /// the army to clear a point, and Burton to walk to one.
    const CAMP_LIMIT: u64 = HZ * 60 * 10;
    const CHARGE_LIMIT: u64 = HZ * 60 * 5;
    const CLEAR_LIMIT: u64 = HZ * 60 * 8;
    const WALK_LIMIT: u64 = HZ * 60 * 3;

    /// How long after an order to charge a building Burton is ordered again while he holds no
    /// charge, as a charge he could not set waits for none, and one that went off left the
    /// building standing.
    const CHARGE_AGAIN: u64 = HZ * 20;

    /// How often Burton is ordered to walk to a point again, as a walk a unit in his way cut
    /// short ends there.
    const WALK_AGAIN: u64 = HZ * 15;

    /// The radius round each point of the route the army clears, and how near Burton comes to
    /// his.
    const ROUTE_RADIUS: i32 = 300;
    const NEAR: Num = Num::int(60);

    /// Where the second camp's vehicles stand, and how far round; how often its infantry is
    /// ordered to crew those still empty, and how many times.
    const VEHICLES_AT: [i32; 2] = [1350, -2100];
    const VEHICLES_RADIUS: Num = Num::int(200);
    const CREW_AGAIN: u64 = HZ * 10;
    const CREW_TRIES: u32 = 12;

    /// The stinger site and the tunnel at the mountain's foot, which the army storms.
    const STINGER: [i32; 2] = [1490, -2730];
    const STINGER_RADIUS: i32 = 220;

    /// A point of the mountain's area, past the stinger site.
    const MOUNTAIN: [i32; 2] = [1400, -2760];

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
        Ok(Self {
            tools: MissionTools::of(packages)?,
            foes: [
                MissionTools::side(packages, "PEnemy")?,
                MissionTools::side(packages, "PEnemy_POW")?,
                MissionTools::side(packages, "PEnemy2")?,
                MissionTools::side(packages, "BLEnemy")?,
            ],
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
        let camp = Assault {
            ground: AssaultGround::Area("POW Camp 01 Area"),
            foes: &self.foes,
            tag: "can_attack",
            spares: &[],
            types: &SQUAD,
            from: AssaultFrom::Map,
        };
        Clearing::new(self.tools, play, packages, camp)?.clear(play, Self::CAMP_LIMIT)?;
        MissionTools::mark(play, &mut steps, "camp");
        let kept = Assault {
            types: &GUARDS,
            ..camp
        };
        let mut guard = Clearing::new(self.tools, play, packages, kept)?;
        for name in CAMP_BUILDINGS {
            self.charge(play, packages, &mut guard, name)?;
        }
        MissionTools::mark(play, &mut steps, "freed");
        let mountain = Self::point(Self::MOUNTAIN);
        play.step_until("the open border", |play| {
            PlayArea::of_match(play.game()).contains(mountain)
        })?;
        MissionTools::mark(play, &mut steps, "border");
        // The infantry walks to each point first, out of the way it stood in as it cleared the
        // last, as Burton, of a team of his own, moves none of the army's units aside.
        for (at, to) in ROUTE {
            let infantry = self.tools.army(play, &INFANTRY)?;
            self.tools.order(play, &infantry, Self::walk(at));
            // The clearing's first orders go a tick after the walk's, past the tick's bound of
            // inputs.
            play.step();
            self.advance(play, packages, at, to)?;
        }
        MissionTools::mark(play, &mut steps, "second camp");
        self.crew(play)?;
        MissionTools::mark(play, &mut steps, "crewed");
        let stinger = Assault {
            ground: AssaultGround::Circle {
                at: Self::STINGER,
                radius: Self::STINGER_RADIUS,
            },
            foes: &self.foes,
            tag: "can_attack",
            spares: &[],
            types: &ARMY,
            from: AssaultFrom::Map,
        };
        Clearing::new(self.tools, play, packages, stinger)?.clear(play, Self::CLEAR_LIMIT)?;
        MissionTools::mark(play, &mut steps, "stinger");
        let burton = play.first_owned(BURTON, self.tools.person)?;
        play.order_as(
            self.tools.person,
            &[Order::one(burton, Self::walk(Self::MOUNTAIN))],
        );
        self.tools.win(play, steps)
    }

    /// Orders Burton to set a timed charge on the map's unit `name`, again 20 s after while the
    /// person holds no charge, so he walks off one whose fuse burns, while `guard` keeps the camp,
    /// until the unit dies.
    fn charge(
        &self,
        play: &mut MatchPlay<'_>,
        packages: &ModePackages,
        guard: &mut Clearing<'_>,
        name: &'static str,
    ) -> Result<(), CheckFailure> {
        let building = play.map_unit(name)?;
        let slot = match_play::slot(
            packages,
            BURTON,
            "timed_charge_americainfantrycolonelburton",
        )?;
        let charge = OrdersDirective::Slot {
            slot,
            target: ActionTarget::Unit(building),
        };
        let mut ordered: Option<u64> = None;
        for tick in 0..Self::CHARGE_LIMIT {
            if play.dead(building) {
                return Ok(());
            }
            let due = ordered.is_none_or(|at| tick - at >= Self::CHARGE_AGAIN);
            if due && play.owned(TIMED_CHARGE, self.tools.person)?.is_empty() {
                let burton = play.first_owned(BURTON, self.tools.person)?;
                play.order_as(self.tools.person, &[Order::one(burton, charge)]);
                ordered = Some(tick);
            }
            guard.look(play)?;
            play.step();
        }
        Err(CheckFailure::NoStep(name))
    }

    /// Clears the foes' fighters round `at` with the army, but their structures, whose tunnels
    /// fell the army while the fighters round them stand, then the detectors left, so none sees
    /// Burton, and walks him to `to` while the army keeps that ground of all but structures, which
    /// keeps it out of his way.
    fn advance(
        &self,
        play: &mut MatchPlay<'_>,
        packages: &ModePackages,
        at: [i32; 2],
        to: [i32; 2],
    ) -> Result<(), CheckFailure> {
        let fighters = Assault {
            ground: AssaultGround::Circle {
                at,
                radius: Self::ROUTE_RADIUS,
            },
            foes: &self.foes,
            tag: "can_attack",
            spares: &["structure"],
            types: &ARMY,
            from: AssaultFrom::Map,
        };
        Clearing::new(self.tools, play, packages, fighters)?.clear(play, Self::CLEAR_LIMIT)?;
        let detectors = Assault {
            tag: "detector",
            spares: &[],
            ..fighters
        };
        Clearing::new(self.tools, play, packages, detectors)?.clear(play, Self::CLEAR_LIMIT)?;
        let mut guard = Clearing::new(self.tools, play, packages, fighters)?;
        let burton = play.first_owned(BURTON, self.tools.person)?;
        let point = Self::point(to);
        for _ in 0..Self::WALK_LIMIT / Self::WALK_AGAIN {
            play.order_as(self.tools.person, &[Order::one(burton, Self::walk(to))]);
            let reached = guard.hold(play, Self::WALK_AGAIN, |play| {
                let units = MatchUnits::of(play.game());
                units.position(burton).ground_offset(point).length() < Self::NEAR
            })?;
            if reached {
                return Ok(());
            }
        }
        Err(CheckFailure::NoStep("Burton's walk"))
    }

    /// Orders the person's infantry into the second camp's empty vehicles, one each, again each
    /// 10 s while both a vehicle and infantry are left; a failure for both left after the last
    /// try.
    fn crew(&self, play: &mut MatchPlay<'_>) -> Result<(), CheckFailure> {
        let vehicles = self.vehicles(play);
        for _ in 0..Self::CREW_TRIES {
            let empty: Vec<StableId> = (vehicles.iter().copied())
                .filter(|&vehicle| !play.dead(vehicle) && play.owner(vehicle).is_none())
                .collect();
            let infantry = self.tools.army(play, &INFANTRY)?;
            if empty.is_empty() || infantry.is_empty() {
                return Ok(());
            }
            let orders: Vec<Order> = (infantry.iter().zip(&empty))
                .map(|(&unit, &target)| Order::one(unit, OrdersDirective::Use { target }))
                .collect();
            play.order_as(self.tools.person, &orders);
            for _ in 0..Self::CREW_AGAIN {
                play.step();
            }
        }
        Err(CheckFailure::NoStep("the second camp's vehicles"))
    }

    /// The vehicles of `VEHICLES` of no player round the second camp's.
    fn vehicles(&self, play: &MatchPlay<'_>) -> Vec<StableId> {
        let game = play.game();
        let types: Vec<UnitType> = (VEHICLES.iter())
            .filter_map(|&name| Units::type_named(game, name))
            .collect();
        let units = MatchUnits::of(game);
        let at = Self::point(Self::VEHICLES_AT);
        (units.all())
            .filter(|(_, unit)| {
                unit.get::<UnitType>()
                    .is_some_and(|kind| types.contains(kind))
            })
            .map(|(id, _)| id)
            .filter(|&id| {
                play.owner(id).is_none()
                    && units.position(id).ground_offset(at).length() < Self::VEHICLES_RADIUS
            })
            .collect()
    }

    /// A move to `to`.
    fn walk(to: [i32; 2]) -> OrdersDirective {
        let Vec3 { x, z, .. } = Self::point(to);
        OrdersDirective::Move {
            to: GroundPoint { x, z },
        }
    }

    /// The point of the ground at `at`.
    fn point([x, z]: [i32; 2]) -> Vec3 {
        Vec3::new(Num::int(x.into()), Num::ZERO, Num::int(z.into()))
    }
}
