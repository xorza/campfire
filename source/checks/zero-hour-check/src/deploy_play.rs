use std::num::NonZeroU32;

use campfire_actions::ActionTarget;
use campfire_capabilities::{Directive, Order};
use campfire_combat::Deployment;
use campfire_harness::MatchUnits;
use campfire_math::{Num, Vec3};
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_players::OrderUnits;
use campfire_progression::{PerkBook, ProgressionDirective};
use campfire_sim::StableId;
use campfire_units::GroundPoint;

use crate::failure::CheckFailure;
use crate::match_play::{self, BaseStarts, MatchPlay, PlayTools};
use crate::pins::DeploySteps;

/// China's war factory, its Nuke Cannon, the Nuke Cannon's train, the science that lets it, and
/// its shell.
const FACTORY: &str = "chinawarfactory";
const CANNON: &str = "chinavehiclenukelauncher";
const TRAIN: &str = "train_chinavehiclenukelauncher";
const SCIENCE: &str = "science_nukelauncher";
const SHELL: &str = "nukecannonshell";

/// China's player slot in the play's match.
const CHINA: u32 = 1;

/// How far from where it stands the Nuke Cannon fires, between its gun's least range of 150 and its
/// range of 350, and how far back it then walks.
const FIRE_AT: i64 = 250;
const BACK: i64 = 100;

/// The deploy play on Tournament Desert (04-capabilities/combat.md, A type may deploy to attack;
/// 09-zero-hour.md, The Nuke Cannon deploys): player 1, America, and player 2, China, each
/// from its base start, ordered nothing but the play's orders. China learns the Nuke Cannon's
/// science for its rank 1 point, and its war factory trains one; ordered to fire at the ground
/// toward the middle of the map, it unpacks, then fires, and ordered to walk back, it packs where
/// it stands, then walks.
#[derive(Debug)]
pub(crate) struct DeployPlay;

impl DeployPlay {
    /// Plays the deploy in a match of `packages` at `rate` ticks a second: its steps, or none, with
    /// each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<DeploySteps> {
        let played = BaseStarts::AMERICA_CHINA.play(packages, rate, tools, Self::steps);
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, of `packages`, from its start's tick.
    fn steps(
        play: &mut MatchPlay<'_>,
        packages: &ModePackages,
    ) -> Result<DeploySteps, CheckFailure> {
        play.step();
        let factory = play.first_owned(FACTORY, CHINA)?;
        let perk = play.game().get_resource::<PerkBook>();
        let perk = perk.and_then(|book| book.names().named(SCIENCE));
        let perk = perk.ok_or(CheckFailure::NoPerk(SCIENCE))?;
        let learn = Order {
            units: OrderUnits::NONE,
            directive: Directive::from(ProgressionDirective::LearnPerk { perk }),
        };
        play.order_as(CHINA, &[learn]);
        play.step();
        let train = OrdersDirective::Slot {
            slot: match_play::slot(packages, FACTORY, TRAIN)?,
            target: ActionTarget::None,
        };
        play.order_as(CHINA, &[Order::one(factory, train)]);
        play.step_until("the Nuke Cannon's train", |play| {
            play.owned(CANNON, CHINA)
                .is_ok_and(|cannons| !cannons.is_empty())
        })?;
        let cannon = play.first_owned(CANNON, CHINA)?;
        play.step_until("the Nuke Cannon's way out", |play| {
            play.destination(cannon).is_none()
        })?;
        let at = MatchUnits::of(play.game()).position(cannon);
        let (one, two) = (play.start(1)?, play.start(2)?);
        let toward = Self::toward(at, [one.x + two.x, one.z + two.z]);
        let off = |reach: i64| GroundPoint {
            x: at.x + toward[0] * Num::int(reach),
            z: at.z + toward[1] * Num::int(reach),
        };
        let fire = OrdersDirective::AttackGround { at: off(FIRE_AT) };
        play.order_as(CHINA, &[Order::one(cannon, fire)]);
        let unpacked = play.step_until("the Nuke Cannon's unpack", |play| {
            Self::deployment(play, cannon) == Deployment::Deployed
        })?;
        let fired = play.step_until("the Nuke Cannon's shot", |play| {
            play.owned(SHELL, CHINA)
                .is_ok_and(|shells| !shells.is_empty())
        })?;
        let stood = MatchUnits::of(play.game()).position(cannon);
        let walk = OrdersDirective::Move { to: off(-BACK) };
        play.order_as(CHINA, &[Order::one(cannon, walk)]);
        let packed = play.step_until("the Nuke Cannon's pack", |play| {
            Self::deployment(play, cannon) == Deployment::Packed
        })?;
        let packed_where_it_stood = MatchUnits::of(play.game()).position(cannon) == stood;
        Ok(DeploySteps {
            unpacked,
            fired,
            packed,
            packed_where_it_stood,
        })
    }

    /// The axis of the ground from `at` toward the middle of the map, of which `twice_middle` is
    /// twice the point, along which the middle lies farther, as a unit step: the way the Nuke
    /// Cannon fires from where it leaves its war factory, as a base start's buildings crowd the
    /// ways out of its base.
    fn toward(at: Vec3, twice_middle: [Num; 2]) -> [Num; 2] {
        let [dx, dz] = [
            twice_middle[0] - at.x * Num::int(2),
            twice_middle[1] - at.z * Num::int(2),
        ];
        let sign = |d: Num| if d < Num::ZERO { -Num::ONE } else { Num::ONE };
        if dx.abs() > dz.abs() {
            [sign(dx), Num::ZERO]
        } else {
            [Num::ZERO, sign(dz)]
        }
    }

    /// Where `unit`, which the match holds, stands in its deploy.
    fn deployment(play: &MatchPlay<'_>, unit: StableId) -> Deployment {
        let units = MatchUnits::of(play.game());
        let deployment = units.unit(unit).get::<Deployment>();
        *deployment.expect("a unit of a type that deploys holds its deployment")
    }
}
