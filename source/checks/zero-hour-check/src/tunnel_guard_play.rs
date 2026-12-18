use std::num::NonZeroU32;

use campfire_capabilities::Order;
use campfire_harness::MatchUnits;
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_units::GroundPoint;

use crate::failure::CheckFailure;
use crate::match_play::{MatchPlay, PlayTools};
use crate::pins::{HZ, TunnelGuardSteps};
use crate::skirmish_ai_play::SkirmishAiPlay;

/// The tick America's army sets out: past GLA's tunnel guard filled its first tunnel.
const ATTACK_TICK: u64 = HZ * 330;

/// The ticks the play runs past `ATTACK_TICK`: past the army's end and the guard's return.
const FIGHT_TICKS: u64 = HZ * 110;

/// GLA's tunnel, and America's ground army that attack-moves to the first: its tanks and its
/// Humvees, as what its bot trains of each depends on the upgrades its scripts research.
const TUNNEL: &str = "glatunnelnetwork";
const ARMY: [&str; 3] = [
    "americatankcrusader",
    "americatankpaladin",
    "americavehiclehumvee",
];

/// GLA's player slot in the play's match, and America's.
const GLA: u32 = 2;
const AMERICA: u32 = 0;

/// GLA's tunnel guard at the hard level, on Tournament Tundra against America's hard bot and
/// China's medium one (09-zero-hour.md, A tunnel guard waits inside): at `ATTACK_TICK` America's
/// bot sends its army to GLA's first tunnel, and the play pins how many ride GLA's tunnels then,
/// the ms until the first leaves, the fewest that ride while the army is about, how many ride
/// `FIGHT_TICKS` after the order, and what GLA's orders dropped.
#[derive(Debug)]
pub(crate) struct TunnelGuardPlay;

impl TunnelGuardPlay {
    /// The bots, by player slot: its level and its faction.
    const BOTS: [[&str; 2]; 3] = [["hard", "america"], ["medium", "china"], ["hard", "gla"]];

    /// Plays the match of `packages` at `rate` ticks a second: what it measured, or none, with
    /// each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<TunnelGuardSteps> {
        let played = SkirmishAiPlay::session(packages, rate, &Self::BOTS)
            .and_then(|session| MatchPlay::play(&session, tools, Self::steps));
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The bots driven to `ATTACK_TICK`, America's tanks sent, and the riders of GLA's tunnels
    /// counted each tick for `FIGHT_TICKS`.
    fn steps(
        play: &mut MatchPlay<'_>,
        packages: &ModePackages,
    ) -> Result<TunnelGuardSteps, CheckFailure> {
        SkirmishAiPlay::drive(play, packages, &Self::BOTS)?;
        while play.tick().get() < ATTACK_TICK {
            play.step();
        }
        let inside = Self::riding(play)?;
        let tunnel = play.first_owned(TUNNEL, GLA)?;
        let at = MatchUnits::of(play.game()).position(tunnel);
        let attack = OrdersDirective::AttackMove {
            to: GroundPoint { x: at.x, z: at.z },
        };
        let mut orders = Vec::new();
        for name in ARMY {
            let units = play.owned(name, AMERICA)?;
            orders.extend(units.into_iter().map(|unit| Order::one(unit, attack)));
        }
        play.order_by_bot(AMERICA, &orders);
        let (mut least, mut first_out) = (inside, None);
        while play.tick().get() < ATTACK_TICK + FIGHT_TICKS {
            play.step();
            let riding = Self::riding(play)?;
            least = least.min(riding);
            if riding < inside && first_out.is_none() {
                first_out = Some((play.tick().get() - ATTACK_TICK) * 1000 / HZ);
            }
        }
        Ok(TunnelGuardSteps {
            inside,
            first_out_ms: first_out,
            least,
            back: Self::riding(play)?,
            drops: play.drops(GLA),
        })
    }

    /// How many ride GLA's tunnels, whole ones and sites alike.
    fn riding(play: &MatchPlay<'_>) -> Result<usize, CheckFailure> {
        let tunnels = play.owned(TUNNEL, GLA)?;
        Ok(tunnels
            .into_iter()
            .map(|tunnel| play.riders(tunnel).len())
            .sum())
    }
}
