use std::num::NonZeroU32;

use campfire_actions::ActionTarget;
use campfire_capabilities::{Directive, Order};
use campfire_common::PlayerSlot;
use campfire_harness::MatchUnits;
use campfire_math::{Num, Vec3};
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_players::{OrderUnits, PlayersWorld};
use campfire_progression::{PerkBook, PlayerPerks, ProgressionDirective};

use crate::failure::CheckFailure;
use crate::match_play::{self, BaseStarts, MatchPlay, PlayTools};
use crate::pins::SpawnSteps;

/// The player slot that casts the power.
const PLAYER: u32 = 0;

/// A play of a power that spawns units at its aim on Tournament Desert (other-powers.md, A unit
/// power is a spawn at the aim; other-powers.md, A spawn may count and scatter): player 1 from
/// its base start, at the rank its science needs, and player 2 from its own, ordered nothing but
/// the play's orders. Player 1 learns the science by its points and casts the power from its
/// command center at a point `aim_m` from its start toward player 2's, on open ground past its
/// base, and the units it spawns stand apart.
#[derive(Debug)]
pub(crate) struct SpawnPlay {
    starts: BaseStarts,
    center: &'static str,
    power: &'static str,
    science: &'static str,
    unit: &'static str,
    aim_m: i64,
}

impl SpawnPlay {
    /// GLA's Rebel Ambush, whose first level rank 3 lets, from a start at rank 5: the cast of
    /// GLA's own lists, the fifth of the six command centers' the import's walk visits, whose
    /// player keeps its cooldown under the first's (other-powers.md, A power's producers share
    /// one cooldown).
    pub(crate) const AMBUSH: Self = Self {
        starts: BaseStarts::GLA_RANK_5_AMERICA,
        center: "glacommandcenter",
        power: "power_superweaponrebelambush_5",
        science: "science_rebelambush1",
        unit: "glainfantryrebel",
        aim_m: 300,
    };

    /// America's Spy Drone, which rank 1 lets.
    pub(crate) const SPY_DRONE: Self = Self {
        starts: BaseStarts::AMERICA_GLA,
        center: "americacommandcenter",
        power: "power_specialpowerspydrone",
        science: "science_spydrone",
        unit: "americavehiclespydrone",
        aim_m: 300,
    };

    /// China's cluster mines, which rank 3 lets: a minefield its cargo plane's bomb lays as it
    /// dies, aimed past the reach of China's base, whose structures would clear its ring.
    pub(crate) const CLUSTER_MINES: Self = Self {
        starts: BaseStarts::CHINA_RANK_3_AMERICA,
        center: "chinacommandcenter",
        power: "power_superweaponclustermines",
        science: "science_clustermines",
        unit: "chinaclustermine",
        aim_m: 450,
    };

    /// Plays the power in a match of `packages` at `rate` ticks a second: its steps, or none, with
    /// each failure in `failures`.
    pub(crate) fn run(
        &self,
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<SpawnSteps> {
        let slot = match_play::slot(&packages, self.center, self.power);
        let played = slot.and_then(|slot| {
            (self.starts).play(packages, rate, tools, |play, _| self.steps(play, slot))
        });
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, from its start's tick, the power in the center's slot `slot`.
    fn steps(&self, play: &mut MatchPlay<'_>, slot: u8) -> Result<SpawnSteps, CheckFailure> {
        play.step();
        let perk = play
            .game()
            .get_resource::<PerkBook>()
            .and_then(|book| book.names().named(self.science))
            .ok_or(CheckFailure::NoPerk(self.science))?;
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
            return Err(CheckFailure::NoPerk(self.science));
        }
        let center = play.first_owned(self.center, PLAYER)?;
        let before = play.owned(self.unit, PLAYER)?;
        let at = play
            .start(1)?
            .step_toward(play.start(2)?, Num::int(self.aim_m));
        let cast = OrdersDirective::Slot {
            slot,
            target: ActionTarget::Point(at),
        };
        play.order(&[Order::one(center, cast)]);
        let spawned = |play: &MatchPlay<'_>| {
            let owned = play.owned(self.unit, PLAYER).unwrap_or_default();
            owned
                .into_iter()
                .filter(|unit| !before.contains(unit))
                .collect::<Vec<_>>()
        };
        play.step_until("the power's spawn", |play| !spawned(play).is_empty())?;
        let units = MatchUnits::of(play.game());
        let spawned: Vec<Vec3> = (spawned(play).into_iter())
            .map(|unit| units.position(unit))
            .collect();
        let grounded = spawned.iter().all(|point| point.y == Num::ZERO);
        let points: Vec<Vec3> = spawned.iter().map(|point| point.ground()).collect();
        let apart = points.iter().enumerate().all(|(index, point)| {
            (points[index + 1..].iter()).all(|other| !point.within(*other, SpawnSteps::GAP))
        });
        let near_m = points
            .iter()
            .map(|point| point.distance(at.ground()).floor())
            .min();
        Ok(SpawnSteps {
            spawned: points.len(),
            apart,
            grounded,
            near_m: near_m.unwrap_or_default(),
        })
    }
}
