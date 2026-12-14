use std::num::NonZeroU32;

use campfire_actions::ActionTarget;
use campfire_capabilities::Order;
use campfire_harness::MatchUnits;
use campfire_math::Num;
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_units::GroundPoint;

use crate::failure::CheckFailure;
use crate::match_play::{
    self, BaseStarts, BuildingDozer, MatchPlay, PlannedBuilding, PlayTools, PlayWalk, STEP_LIMIT,
};
use crate::pins::StealSteps;

/// America's dozer and the supply center it builds, and China's Black Lotus who walks to it.
const DOZER: &str = "americavehicledozer";
const LOTUS: &str = "chinainfantryblacklotus";

/// The players' slots in the play's match.
const AMERICA: u32 = 0;
const CHINA: u32 = 1;

/// How far from the supply center's middle the Black Lotus stands, within her steal's reach of
/// 150 from its edge.
const STEAL_STAND: i64 = 150;

/// A steal play on Tournament Desert (04-capabilities/actions.md, A steal moves money between
/// players): player 1, America, from its standard start, which no base defends, and player 2,
/// China, from its base start, ordered nothing but the play's orders. America's dozer builds a
/// power plant and a supply center by its start; China learns `sciences`, its Black Lotus walks
/// within her reach of the supply center, and China's `thief` casts its `steal` at it.
#[derive(Debug)]
pub(crate) struct StealPlay {
    starts: BaseStarts,
    sciences: &'static [&'static str],
    thief: &'static str,
    steal: &'static str,
}

impl StealPlay {
    /// The Black Lotus's steal of cash (09-zero-hour.md, A special ability is a cast).
    pub(crate) const BLACK_LOTUS: Self = Self {
        starts: BaseStarts::STANDARD_AMERICA_CHINA,
        sciences: &[],
        thief: LOTUS,
        steal: "steal_cash_chinainfantryblacklotus",
    };

    /// China's Cash Hack from its command center, at rank 3 of its second science, which the
    /// Black Lotus's sight aims (09-zero-hour.md, A cash hack is a steal).
    pub(crate) const CASH_HACK: Self = Self {
        starts: BaseStarts::STANDARD_AMERICA_RANK_3_CHINA,
        sciences: &["science_cashhack1", "science_cashhack2"],
        thief: "chinacommandcenter",
        steal: "power_superweaponcashhack",
    };

    /// America's power plant, which its supply center needs, and the supply center, by player 1's
    /// start, clear of the cliffs, at America's `PlacementViewAngle`.
    const POWER_PLANT: PlannedBuilding = PlannedBuilding {
        unit: "americapowerplant",
        action: "build_americapowerplant",
        at: [855, -584, -135],
    };
    const SUPPLY_CENTER: PlannedBuilding = PlannedBuilding {
        unit: "americasupplycenter",
        action: "build_americasupplycenter",
        at: [855, -724, -135],
    };

    /// Plays the steal in a match of `packages` at `rate` ticks a second: its steps, or none,
    /// with each failure in `failures`.
    pub(crate) fn run(
        &self,
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<StealSteps> {
        let steal = match_play::slot(&packages, self.thief, self.steal);
        let played = steal.and_then(|steal| {
            (self.starts).play(packages, rate, tools, |play, packages| {
                self.steps(play, packages, steal)
            })
        });
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play` of `packages`, from its start's tick, the steal in its slot
    /// `steal`.
    fn steps(
        &self,
        play: &mut MatchPlay<'_>,
        packages: &ModePackages,
        steal: u8,
    ) -> Result<StealSteps, CheckFailure> {
        play.step();
        for science in self.sciences {
            play.learn(CHINA, science)?;
        }
        let dozer = play.first_owned(DOZER, AMERICA)?;
        let lotus = play.first_owned(LOTUS, CHINA)?;
        let thief = play.first_owned(self.thief, CHINA)?;
        let builder = BuildingDozer {
            unit: DOZER,
            id: dozer,
        };
        play.build(packages, builder, Self::POWER_PLANT)?;
        play.build(packages, builder, Self::SUPPLY_CENTER)?;
        let supply_center = play.first_owned(Self::SUPPLY_CENTER.unit, AMERICA)?;
        // She walks within her steal's reach of the supply center first, as a cast aims only at
        // what its team sees.
        let units = MatchUnits::of(play.game());
        let center = units.position(supply_center);
        let away = (units.position(lotus) - center).ground().normalized();
        let away = away.ok_or(CheckFailure::NoStep("the Black Lotus's approach"))?;
        let stand = center + away * Num::int(STEAL_STAND);
        play.walk(&[PlayWalk {
            player_slot: CHINA,
            unit: lotus,
            to: GroundPoint {
                x: stand.x,
                z: stand.z,
            },
        }])?;
        let money = MatchUnits::of(play.game()).resource("money");
        let money = money.ok_or(CheckFailure::NoStep("the steal's money"))?;
        let amounts = |play: &MatchPlay<'_>| {
            let units = MatchUnits::of(play.game());
            [AMERICA, CHINA].map(|player_slot| units.amount(player_slot, money))
        };
        let order = OrdersDirective::Slot {
            slot: steal,
            target: ActionTarget::Unit(supply_center),
        };
        play.order_as(CHINA, &[Order::one(thief, order)]);
        // The steal's tick is the one America's money falls in, as either player earns by its own
        // means meanwhile.
        for _ in 0..STEP_LIMIT {
            let [america, china] = amounts(play);
            play.step();
            let [now_america, now_china] = amounts(play);
            if now_america < america {
                return Ok(StealSteps {
                    lost: america - now_america,
                    stolen: now_china - china,
                });
            }
        }
        Err(CheckFailure::NoStep("the steal"))
    }
}
