use std::num::NonZeroU32;

use campfire_actions::{ActionTarget, SlotTime};
use campfire_capabilities::Order;
use campfire_harness::MatchUnits;
use campfire_math::Num;
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_sim::StableId;
use campfire_units::{GroundPoint, Life, Owner};

use crate::failure::CheckFailure;
use crate::match_play::{self, BaseStarts, BuildingDozer, MatchPlay, PlannedBuilding, PlayTools};
use crate::pins::{HZ, SuperweaponMeasures, SuperweaponSteps};

/// The player slot that fires the superweapon, and the one it fires at.
const PLAYER: u32 = 0;
const ENEMY: u32 = 1;

/// Where player 2's dozers walk at the start, half way between the starts by the map's west
/// edge, past the reach in which an idle dozer repairs a building, so that no repair hides the
/// strike's damage.
const AWAY: GroundPoint = GroundPoint {
    x: Num::int(200),
    z: Num::int(-1300),
};

/// The seconds the play watches its strike for, past the Particle Cannon's beam of 14.5 s and
/// the Nuclear Missile's flight and its blast's.
const STRIKE_SECONDS: u64 = 30;

/// A superweapon's play on Tournament Desert (04-capabilities/actions.md, An action may start
/// cooling; 04-capabilities/actions.md, A cooldown may wait while its action is blocked): player 1,
/// of the superweapon's faction, and player 2, from their base starts, ordered nothing but the
/// play's orders. Player 1's base spawns the superweapon whole, which starts its timer, and its
/// dozer builds power plants until its player's power covers the base; it waits the timer out, the
/// ticks its player stood short added, then fires at player 2's command center, whose dozers
/// walked away from it at the start.
#[derive(Debug)]
pub(crate) struct SuperweaponPlay {
    starts: BaseStarts,
    weapon: &'static str,
    power: &'static str,
    dozer: &'static str,
    plants: &'static [PlannedBuilding],
    center: &'static str,
    enemy_dozer: &'static str,
}

impl SuperweaponPlay {
    /// America's Particle Cannon, whose base's 22 of drain its one plant of 5 leaves short, so its
    /// dozer builds four more, 25 of 22.
    pub(crate) const CANNON: Self = Self {
        starts: BaseStarts::AMERICA_CHINA,
        weapon: "americaparticlecannonuplink",
        power: "power_superweaponparticleuplinkcannon",
        dozer: "americavehicledozer",
        plants: &[
            PlannedBuilding {
                unit: "americapowerplant",
                action: "build_americapowerplant",
                at: [855, -250, -135],
            },
            PlannedBuilding {
                unit: "americapowerplant",
                action: "build_americapowerplant",
                at: [955, -250, -135],
            },
            PlannedBuilding {
                unit: "americapowerplant",
                action: "build_americapowerplant",
                at: [1055, -250, -135],
            },
            PlannedBuilding {
                unit: "americapowerplant",
                action: "build_americapowerplant",
                at: [1155, -250, -135],
            },
        ],
        center: "chinacommandcenter",
        enemy_dozer: "chinavehicledozer",
    };

    /// China's Nuclear Missile, whose base's 19 of drain its one plant of 10 leaves short, so its
    /// dozer builds one more, 20 of 19.
    pub(crate) const NUKE: Self = Self {
        starts: BaseStarts::CHINA_AMERICA,
        weapon: "chinanuclearmissilelauncher",
        power: "power_superweaponneutronmissile",
        dozer: "chinavehicledozer",
        plants: &[PlannedBuilding {
            unit: "chinapowerplant",
            action: "build_chinapowerplant",
            at: [1005, -250, -45],
        }],
        center: "americacommandcenter",
        enemy_dozer: "americavehicledozer",
    };

    /// GLA's Scud Storm, of a faction of no power, whose worker builds nothing.
    pub(crate) const SCUD_STORM: Self = Self {
        starts: BaseStarts::GLA_AMERICA,
        weapon: "glascudstorm",
        power: "power_superweaponscudstorm",
        dozer: "glainfantryworker",
        plants: &[],
        center: "americacommandcenter",
        enemy_dozer: "americavehicledozer",
    };

    /// Plays the superweapon in a match of `packages` at `rate` ticks a second: its steps, or
    /// none, with each failure in `failures`.
    pub(crate) fn run(
        &self,
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<SuperweaponSteps> {
        let slot = match_play::slot(&packages, self.weapon, self.power);
        let played = slot.and_then(|slot| {
            self.starts.play(packages, rate, tools, |play, packages| {
                self.steps(play, packages, slot)
            })
        });
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, of `packages`, from its start's tick, the superweapon's power
    /// in its slot `slot`.
    fn steps(
        &self,
        play: &mut MatchPlay<'_>,
        packages: &ModePackages,
        slot: u8,
    ) -> Result<SuperweaponSteps, CheckFailure> {
        play.step();
        let weapon = play.first_owned(self.weapon, PLAYER)?;
        let away = OrdersDirective::Move { to: AWAY };
        let dozers = play.owned(self.enemy_dozer, ENEMY)?;
        let orders: Vec<Order> = dozers
            .iter()
            .map(|&dozer| Order::one(dozer, away))
            .collect();
        play.order_as(ENEMY, &orders);
        let started = Self::time(play, weapon, slot)?;
        let timer_ms = started.ready_at.get() * 1000 / HZ;
        let builder = BuildingDozer {
            unit: self.dozer,
            id: self.builder(play)?,
        };
        let held = match self.plants.first() {
            Some(plant) => play.owned(plant.unit, PLAYER)?.len(),
            None => 0,
        };
        for (at, &plant) in self.plants.iter().enumerate() {
            play.build_of(packages, builder, plant, held + at + 1)?;
        }
        let waiting = |play: &MatchPlay<'_>| {
            let time = Self::time(play, weapon, slot);
            time.map_or(true, |time| time.waits_from.is_some())
        };
        Self::step_while(play, "the power to cover the base", HZ, waiting)?;
        let ready = Self::time(play, weapon, slot)?.ready_at;
        let waited = ready.get() - started.ready_at.get();
        let bound = timer_ms * HZ / 1000;
        Self::step_while(play, "the superweapon's timer", bound, |play| {
            play.tick() < ready
        })?;
        let center = play.first_owned(self.center, ENEMY)?;
        let at = MatchUnits::of(play.game()).position(center);
        let life = Self::left(play, center);
        let enemies = Self::enemies(play);
        let fire = OrdersDirective::Slot {
            slot,
            target: ActionTarget::Point(at),
        };
        let ordered = play.tick();
        play.order(&[Order::one(weapon, fire)]);
        play.step();
        let again = Self::time(play, weapon, slot)?.ready_at;
        let again_ms = (again.get() - ordered.get()) * 1000 / HZ;
        let mut struck = None;
        let mut least = life;
        for ticks in 1..=STRIKE_SECONDS * HZ {
            let left = Self::left(play, center);
            if struck.is_none() && left < life {
                struck = Some(ticks);
            }
            least = least.min(left);
            play.step();
        }
        let struck = struck.ok_or(CheckFailure::NoStep("the superweapon's strike"))?;
        let killed = enemies.iter().filter(|&&unit| play.dead(unit)).count();
        Ok(SuperweaponSteps {
            measures: SuperweaponMeasures {
                waited,
                struck,
                dealt: life - least,
                killed: u32::try_from(killed).expect("a match's units count in a u32"),
            },
            timer_ms,
            again_ms,
        })
    }

    /// Player 1's dozer nearest its first plant, which its base walls in least.
    fn builder(&self, play: &MatchPlay<'_>) -> Result<StableId, CheckFailure> {
        let dozers = play.owned(self.dozer, PLAYER)?;
        let units = MatchUnits::of(play.game());
        let Some(plant) = self.plants.first() else {
            return play.first_owned(self.dozer, PLAYER);
        };
        let [x, z, _] = plant.at.map(Num::int);
        let apart = |&dozer: &StableId| {
            let at = units.position(dozer);
            (at.x - x).abs() + (at.z - z).abs()
        };
        let nearest = dozers.into_iter().min_by_key(apart);
        nearest.ok_or(CheckFailure::NoStartUnit {
            player_slot: PLAYER,
            unit: self.dozer,
        })
    }

    /// The times of the slot `slot` of `weapon`; a failure once it is gone or holds no such
    /// slot.
    fn time(play: &MatchPlay<'_>, weapon: StableId, slot: u8) -> Result<SlotTime, CheckFailure> {
        if play.dead(weapon) {
            return Err(CheckFailure::NoStep("the superweapon standing"));
        }
        let time = play.times(weapon).slot(slot);
        time.ok_or(CheckFailure::NoStep("the superweapon's slot"))
    }

    /// Runs ticks while `going` holds, at most `bound`; a failure past it, of the step `what`.
    fn step_while(
        play: &mut MatchPlay<'_>,
        what: &'static str,
        bound: u64,
        going: impl Fn(&MatchPlay<'_>) -> bool,
    ) -> Result<(), CheckFailure> {
        for _ in 0..bound {
            if !going(play) {
                return Ok(());
            }
            play.step();
        }
        if going(play) {
            return Err(CheckFailure::NoStep(what));
        }
        Ok(())
    }

    /// The life `unit` holds, none once it is gone.
    fn left(play: &MatchPlay<'_>, unit: StableId) -> Num {
        play.life(unit).unwrap_or(Num::ZERO)
    }

    /// The living units player 2 owns.
    fn enemies(play: &MatchPlay<'_>) -> Vec<StableId> {
        let units = MatchUnits::of(play.game()).all();
        let owned = units.filter(|(_, unit)| {
            let owner = unit.get::<Owner>();
            owner.is_some_and(|owner| owner.player_slot().get() == ENEMY)
        });
        let living =
            owned.filter(|(_, unit)| unit.get::<Life>().is_some_and(|life| !life.is_empty()));
        living.map(|(id, _)| id).collect()
    }
}
