use std::num::{NonZeroU32, NonZeroU64};

use campfire_capabilities::{Directive, Order};
use campfire_common::{PlayerSlot, Ticks};
use campfire_harness::MatchUnits;
use campfire_math::Num;
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_players::{OrderUnits, PlayersWorld};
use campfire_progression::{PerkBook, PlayerPerks, ProgressionDirective};
use campfire_units::{BuildTarget, GroundPoint};

use crate::failure::CheckFailure;
use crate::match_play::{self, BaseStarts, MatchPlay, PlayTools};
use crate::pins::ConstructSteps;

/// The player slot that places the power.
const PLAYER: u32 = 0;

/// How far from its start toward the other's a play places its power, on open ground past its
/// base.
const AIM_M: i64 = 300;

/// GLA's Sneak Attack on Tournament Desert from a start at rank 5 (other-powers.md, A power that
/// constructs is a build; other-powers.md, A start becomes its tunnel): player 1 learns its
/// science by its points and places its start from its command center at a point `AIM_M` from
/// its start toward player 2's, whose start becomes its tunnel where it stood once its life ends.
#[derive(Debug)]
pub(crate) struct ConstructPlay;

impl ConstructPlay {
    const CENTER: &'static str = "glacommandcenter";
    const POWER: &'static str = "power_superweaponsneakattack";
    const SCIENCE: &'static str = "science_sneakattack";
    const START: &'static str = "glasneakattacktunnelnetworkstart";
    const TUNNEL: &'static str = "glasneakattacktunnelnetwork";

    /// Plays the power in a match of `packages` at `rate` ticks a second: its steps, or none, with
    /// each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<ConstructSteps> {
        let slot = match_play::slot(&packages, Self::CENTER, Self::POWER);
        let played = slot.and_then(|slot| {
            BaseStarts::GLA_RANK_5_AMERICA.play(packages, rate, tools, |play, _| {
                Self::steps(play, slot, rate)
            })
        });
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play` at `rate`, from its start's tick, the power in the center's slot
    /// `slot`.
    fn steps(
        play: &mut MatchPlay<'_>,
        slot: u8,
        rate: NonZeroU32,
    ) -> Result<ConstructSteps, CheckFailure> {
        play.step();
        let perk = play
            .game()
            .get_resource::<PerkBook>()
            .and_then(|book| book.names().named(Self::SCIENCE))
            .ok_or(CheckFailure::NoPerk(Self::SCIENCE))?;
        let learn = Order {
            units: OrderUnits::NONE,
            directive: Directive::from(ProgressionDirective::LearnPerk { perk }),
        };
        play.order(&[learn]);
        play.step();
        let player = play.game().player_entity(PlayerSlot::new(PLAYER));
        let player = player.ok_or(CheckFailure::ProductionStart)?;
        let held = play.game().get::<PlayerPerks>(player);
        if !held.is_some_and(|held| held.holds(perk)) {
            return Err(CheckFailure::NoPerk(Self::SCIENCE));
        }
        let center = play.first_owned(Self::CENTER, PLAYER)?;
        let aim = play.start(1)?.step_toward(play.start(2)?, Num::int(AIM_M));
        let place = OrdersDirective::Build {
            slot,
            target: BuildTarget::Point {
                at: GroundPoint { x: aim.x, z: aim.z },
                angle: Num::ZERO,
            },
        };
        play.order(&[Order::one(center, place)]);
        play.step_until("the power's start", |play| {
            play.owned(Self::START, PLAYER)
                .is_ok_and(|starts| !starts.is_empty())
        })?;
        let placed = play.tick();
        let [start] = <[_; 1]>::try_from(play.owned(Self::START, PLAYER)?)
            .map_err(|_| CheckFailure::ProductionStart)?;
        let stood = MatchUnits::of(play.game()).position(start).ground();
        play.step_until("the power's tunnel", |play| {
            play.owned(Self::TUNNEL, PLAYER)
                .is_ok_and(|tunnels| !tunnels.is_empty())
        })?;
        let lived = play.tick().since(placed).map_or(0, Ticks::get);
        let [tunnel] = <[_; 1]>::try_from(play.owned(Self::TUNNEL, PLAYER)?)
            .map_err(|_| CheckFailure::ProductionStart)?;
        let units = MatchUnits::of(play.game());
        Ok(ConstructSteps {
            at_aim: stood == aim.ground(),
            lived_ms: lived * 1000 / NonZeroU64::from(rate),
            in_place: units.position(tunnel).ground() == stood,
        })
    }
}
