use std::cell::Cell;
use std::num::NonZeroU32;

use campfire_actions::ActionTarget;
use campfire_airfields::Sortie;
use campfire_capabilities::Order;
use campfire_harness::{FixedSession, MatchUnits};
use campfire_math::Num;
use campfire_mode::{OptionPicks, OptionValue, PlayerSlotPick};
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_production::TrainQueue;
use campfire_protocol::PlayerSlotPlan;
use campfire_sim::StableId;
use campfire_units::{GroundPoint, Life, SeenBy};
use campfire_values::Team;

use crate::failure::CheckFailure;
use crate::match_play::{self, MatchPlay, PlayTools, PlayWalk, START_MONEY};
use crate::pins::{AircraftTicks, AuroraTicks, ComancheTicks, HelixTicks};

/// The player slots of the play: America, and China.
const AMERICA: u32 = 0;
const CHINA: u32 = 1;
/// America's airfield, its Aurora and the Aurora's train, its Comanche, the Avenger that shoots
/// it, and the Crusader the Helix bombs; China's command center, the Aurora's target.
const AIRFIELD: &str = "americaairfield";
const AURORA: &str = "americajetaurora";
const TRAIN: &str = "train_americajetaurora";
const COMANCHE: &str = "americavehiclecomanche";
const AVENGER: &str = "americatankavenger";
const CRUSADER: &str = "americatankcrusader";
const TARGET: &str = "chinacommandcenter";
/// China's Helix, its research of the napalm bomb, the bomb's cast and the bomb.
const HELIX: &str = "chinavehiclehelix";
const RESEARCH: &str = "research_upgrade_helixnapalmbomb";
const DROP: &str = "drop_bomb_chinavehiclehelix";
const BOMB: &str = "napalmbomb";
/// The stat a drive set changes.
const SPEED: &str = "move_speed";

/// Zero Hour's aircraft left on Tournament Desert (04-capabilities/airfields.md, Runs): player 1,
/// America, and player 2, China, each from its base start, ordered nothing but the play's orders.
/// America's airfield trains an Aurora, which flies at China's command center, strikes it at
/// its attack's speed as China's guns fire behind it, and turns home at its sluggish speed, at
/// which those guns shoot it down;
/// America's Avenger shoots its own Comanche, which, right-clicked onto the airfield, lands beside
/// it, heals and lifts off whole; and China's Helix researches its napalm bomb and drops it on
/// America's Crusader, walked to the middle of the map, where it bursts.
#[derive(Debug)]
pub(crate) struct AircraftPlay;

impl AircraftPlay {
    /// Plays the aircraft in a match of `packages` at `rate` ticks a second: the ticks of their
    /// steps, the Aurora's speeds and the lives they leave; a failure goes to `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<AircraftTicks> {
        let start_money: OptionValue = START_MONEY.parse().expect("the play's option");
        let picks = match OptionPicks::named(&packages.data().options, &[start_money]) {
            Ok(picks) => picks,
            Err(error) => {
                failures.push(CheckFailure::Options(error));
                return None;
            }
        };
        let player_slot_picks: Vec<PlayerSlotPick> = [
            "0:faction=america",
            "0:start=base",
            "1:faction=china",
            "1:start=base",
        ]
        .map(|pick| pick.parse().expect("the play's pick"))
        .into();
        let session = FixedSession::planned(packages, [PlayerSlotPlan::Player; 2])
            .rate(rate)
            .each_picked_in_order("start_place")
            .picked(picks.places())
            .player_slot_picked(&player_slot_picks);
        match MatchPlay::play(&session, tools, Self::steps) {
            Ok(played) => Some(played),
            Err(failure) => {
                failures.push(failure);
                None
            }
        }
    }

    /// The steps in `play` of `packages`, after its start's tick.
    fn steps(
        play: &mut MatchPlay<'_>,
        packages: &ModePackages,
    ) -> Result<AircraftTicks, CheckFailure> {
        play.step();
        Ok(AircraftTicks {
            aurora: Self::aurora(play, packages)?,
            comanche: Self::comanche(play)?,
            helix: Self::helix(play, packages)?,
        })
    }

    /// The Aurora's steps: its train, its flight until it sees its target, its first hit, its way
    /// home and its fall, its speed at its fastest from its attack's order to its way home and as
    /// it turns home, its life then and the target's lowest.
    fn aurora(
        play: &mut MatchPlay<'_>,
        packages: &ModePackages,
    ) -> Result<AuroraTicks, CheckFailure> {
        let airfield = play.first_owned(AIRFIELD, AMERICA)?;
        let target = play.first_owned(TARGET, CHINA)?;
        let train = OrdersDirective::Slot {
            slot: match_play::slot(packages, AIRFIELD, TRAIN)?,
            target: ActionTarget::None,
        };
        let trained = play.until(airfield, train, |play| {
            Ok(!play.owned(AURORA, AMERICA)?.is_empty())
        })?;
        let aurora = play.first_owned(AURORA, AMERICA)?;
        // It flies toward the target until its team sees it, as an attack aims only at what its
        // team sees, and strikes it from there.
        let units = MatchUnits::of(play.game());
        let at = units.position(target);
        let team = *units.unit(aurora).get::<Team>().expect("a unit's team");
        let fly = OrdersDirective::Move {
            to: GroundPoint { x: at.x, z: at.z },
        };
        play.order(&[Order::one(aurora, fly)]);
        let seen = Self::flying(play, aurora, "the Aurora's sight of its target", |play| {
            let units = MatchUnits::of(play.game());
            let seen = units
                .unit(target)
                .get::<SeenBy>()
                .and_then(|seen| seen.get());
            seen.is_some_and(|teams| teams.contains(team))
        })?;
        let life = play.life(target);
        let fastest = Cell::new(play.stat(aurora, SPEED)?);
        let speed = |play: &MatchPlay<'_>| play.stat(aurora, SPEED).expect("a stat read before");
        let lowest = Cell::new(life);
        let watch = |play: &MatchPlay<'_>| {
            fastest.set(fastest.get().max(speed(play)));
            lowest.set(lowest.get().min(play.life(target)));
        };
        play.order(&[Order::one(aurora, OrdersDirective::Attack { target })]);
        let hit = Self::flying(play, aurora, "the Aurora's hit", |play| {
            watch(play);
            play.life(target) != life
        })?;
        let sortie = |play: &MatchPlay<'_>| {
            let units = MatchUnits::of(play.game());
            units.unit(aurora).get::<Sortie>().copied()
        };
        let home = Self::flying(play, aurora, "the Aurora's way home", |play| {
            watch(play);
            sortie(play) == Some(Sortie::Home)
        })?;
        let home_speed = speed(play);
        let run_life = play.life(aurora);
        // Slowed over China's base, it falls to the guns its run passed unhurt.
        let down = play.step_until("the Aurora's fall", |play| {
            lowest.set(lowest.get().min(play.life(target)));
            play.dead(aurora)
        })?;
        let floor = |life: Option<Num>| life.map_or(0, Num::floor);
        Ok(AuroraTicks {
            trained,
            seen,
            hit,
            home,
            down,
            run_speed: fastest.get().floor(),
            home_speed: home_speed.floor(),
            run_life: floor(run_life),
            target_life: floor(lowest.get()),
        })
    }

    /// The Comanche's steps: the Avenger's fire until it is hurt, and from its order to dock at
    /// the airfield, its landing, its heal and its lift.
    fn comanche(play: &mut MatchPlay<'_>) -> Result<ComancheTicks, CheckFailure> {
        let comanche = play.first_owned(COMANCHE, AMERICA)?;
        let avenger = play.first_owned(AVENGER, AMERICA)?;
        let airfield = play.first_owned(AIRFIELD, AMERICA)?;
        let fire = OrdersDirective::ForceAttack { target: comanche };
        play.order(&[Order::one(avenger, fire)]);
        let hurt = play.step_until("the Comanche's wounds", |play| {
            play.life_of(comanche).is_some_and(|life| !life.is_whole())
        })?;
        play.order(&[Order::one(avenger, OrdersDirective::Stop)]);
        let height = |play: &MatchPlay<'_>| MatchUnits::of(play.game()).position(comanche).y;
        let dock = OrdersDirective::Dock { target: airfield };
        play.order(&[Order::one(comanche, dock)]);
        let landed = play.step_until("the Comanche's landing", |play| height(play) <= Num::ZERO)?;
        let healed = play.step_until("the Comanche's heal", |play| {
            play.life_of(comanche).is_some_and(Life::is_whole)
        })?;
        let lifted = play.step_until("the Comanche's lift", |play| height(play) > Num::ZERO)?;
        Ok(ComancheTicks {
            hurt,
            landed,
            healed,
            lifted,
        })
    }

    /// The Helix's steps, after the Crusader's walk to the middle of the map: from its order the
    /// Helix's research of its bomb, then the bomb's recharge, and from its cast at the Crusader
    /// the bomb's drop and its burst, and the Crusader's life after.
    fn helix(
        play: &mut MatchPlay<'_>,
        packages: &ModePackages,
    ) -> Result<HelixTicks, CheckFailure> {
        let (one, two) = (play.start(1)?, play.start(2)?);
        let middle = GroundPoint {
            x: (one.x + two.x) / Num::int(2),
            z: (one.z + two.z) / Num::int(2),
        };
        let crusader = play.nearest_owned(CRUSADER, AMERICA, middle)?;
        play.walk(&[PlayWalk {
            player_slot: AMERICA,
            unit: crusader,
            to: middle,
        }])?;
        let helix = play.first_owned(HELIX, CHINA)?;
        let research = OrdersDirective::Slot {
            slot: match_play::slot(packages, HELIX, RESEARCH)?,
            target: ActionTarget::None,
        };
        let queued = |play: &MatchPlay<'_>| {
            let units = MatchUnits::of(play.game());
            let queue = units.unit(helix).get::<TrainQueue>();
            queue.is_some_and(|queue| !queue.entries().is_empty())
        };
        play.order_as(CHINA, &[Order::one(helix, research)]);
        play.step();
        if !queued(play) {
            return Err(CheckFailure::NoStep("the Helix's research"));
        }
        let researched = 1 + play.step_until("the Helix's research", |play| !queued(play))?;
        // The research recharges the bomb, ready its reload after.
        let slot = match_play::slot(packages, HELIX, DROP)?;
        let ready = play.step_until("the Helix's bomb ready", |play| {
            let time = play.times(helix).slot(slot);
            time.is_some_and(|time| time.ready_at <= play.tick())
        })?;
        let at = MatchUnits::of(play.game()).position(crusader);
        let drop = OrdersDirective::Slot {
            slot,
            target: ActionTarget::Point(at),
        };
        play.order_as(CHINA, &[Order::one(helix, drop)]);
        let bomb = Cell::new(None);
        let dropped = play.step_until("the Helix's bomb", |play| {
            bomb.set(Self::bomb(play));
            bomb.get().is_some()
        })?;
        let bomb = bomb.get().expect("the bomb fell");
        let burst = play.step_until("the bomb's burst", |play| play.dead(bomb))?;
        Ok(HelixTicks {
            researched,
            ready,
            dropped,
            burst,
            crusader_life: play.life(crusader).map_or(0, Num::floor),
        })
    }

    /// The ticks `play` runs until `done` holds of `unit`, which it checks only while the unit
    /// lives; a failure of `step` once it dies or past the limit.
    fn flying(
        play: &mut MatchPlay<'_>,
        unit: StableId,
        step: &'static str,
        done: impl Fn(&MatchPlay<'_>) -> bool,
    ) -> Result<u64, CheckFailure> {
        let ticks = play.step_until(step, |play| play.dead(unit) || done(play))?;
        if play.dead(unit) {
            return Err(CheckFailure::AircraftDown(step));
        }
        Ok(ticks)
    }

    /// China's napalm bomb, none before it drops.
    fn bomb(play: &MatchPlay<'_>) -> Option<StableId> {
        let owned = play.owned(BOMB, CHINA).ok()?;
        owned.first().copied()
    }
}
