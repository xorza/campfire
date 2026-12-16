use std::cell::Cell;
use std::num::{NonZeroU32, NonZeroU64};

use campfire_capabilities::Order;
use campfire_harness::MatchUnits;
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_sim::StableId;
use campfire_units::{Life, Unfinished};

use crate::failure::CheckFailure;
use crate::match_play::{BaseStarts, MatchPlay, PlayTools};
use crate::pins::HoleSteps;

/// GLA's barracks, the hole it leaves, and the units of GLA's base start that shoot it.
const BARRACKS: &str = "glabarracks";
const HOLE: &str = "glabarracks_hole";
const SHOOTERS: [&str; 2] = ["glatankscorpion", "glavehiclerocketbuggy"];

/// GLA's player slot in the play's match.
const GLA: u32 = 0;

/// The hole play on Tournament Desert (09-zero-hour.md, A hole is its building's death;
/// 04-capabilities/production.md, A hole rebuilds its building): player 1, GLA, and player 2,
/// America, each from its base start, ordered nothing but the play's orders. GLA's Scorpions and Rocket Buggies
/// force-attack its barracks until it dies, and stop; a hole of GLA stands in its place, a worker
/// comes out of it after its delay and places the barracks' site there for nothing, and builds
/// it at GLA's speed of no power, and the hole and the worker go as it completes.
#[derive(Debug)]
pub(crate) struct HolePlay;

impl HolePlay {
    /// Plays the hole in a match of `packages` at `rate` ticks a second: its steps, or none, with
    /// each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<HoleSteps> {
        let played =
            BaseStarts::GLA_AMERICA.play(packages, rate, tools, |play, _| Self::steps(play, rate));
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, at `rate` ticks a second, from its start's tick.
    fn steps(play: &mut MatchPlay<'_>, rate: NonZeroU32) -> Result<HoleSteps, CheckFailure> {
        play.step();
        let barracks = play.first_owned(BARRACKS, GLA)?;
        let place = MatchUnits::of(play.game()).position(barracks);
        let mut shooters = Vec::new();
        for name in SHOOTERS {
            shooters.extend(play.owned(name, GLA)?);
        }
        let attack = OrdersDirective::ForceAttack { target: barracks };
        let orders: Vec<Order> = (shooters.iter())
            .map(|&shooter| Order::one(shooter, attack))
            .collect();
        play.order_as(GLA, &orders);
        play.step_until("the barracks' death", |play| play.dead(barracks))?;
        let stop: Vec<Order> = (shooters.iter())
            .map(|&shooter| Order::one(shooter, OrdersDirective::Stop))
            .collect();
        play.order_as(GLA, &stop);
        let died = play.tick().get() - 1;
        let holes = play.owned(HOLE, GLA)?;
        let hole = holes.first().copied();
        let in_place = hole.is_some_and(|hole| MatchUnits::of(play.game()).position(hole) == place);
        let money = MatchUnits::of(play.game()).resource("money");
        let money = money.ok_or(CheckFailure::NoStep("GLA's money"))?;
        // GLA's money as the site's tick starts: each check's is the next tick's start, as
        // GLA's black market pays now and then.
        let before = Cell::new(play.money(money));
        play.step_until("the barracks' site", |play| {
            let placed = (play.owned(BARRACKS, GLA)).is_ok_and(|sites| !sites.is_empty());
            if !placed {
                before.set(play.money(money));
            }
            placed
        })?;
        let placed = play.tick().get() - 1;
        let paid = before.get() - play.money(money);
        let site = play.first_owned(BARRACKS, GLA)?;
        let site_in_place = MatchUnits::of(play.game()).position(site) == place;
        play.step_until("the barracks rebuilt", |play| Self::finished(play, site))?;
        let built = play.tick().get() - 1;
        let ms = |ticks: u64| ticks * 1000 / NonZeroU64::from(rate);
        let gone = hole.is_some_and(|hole| play.dead(hole));
        Ok(HoleSteps {
            hole: hole.is_some() && in_place,
            site_in_place,
            rebuild_ms: ms(placed - died),
            build_ms: ms(built - placed),
            paid,
            gone,
        })
    }

    /// Whether `site` stands finished and whole.
    fn finished(play: &MatchPlay<'_>, site: StableId) -> bool {
        let units = MatchUnits::of(play.game());
        let unit = units.unit(site);
        unit.get::<Unfinished>().is_none() && unit.get::<Life>().is_some_and(|life| life.is_whole())
    }
}
