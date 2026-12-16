use std::cell::Cell;
use std::num::{NonZeroU32, NonZeroU64};

use campfire_actions::ActionTarget;
use campfire_capabilities::Order;
use campfire_harness::MatchUnits;
use campfire_math::Vec3;
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_sim::StableId;
use campfire_units::{Owner, Units};
use campfire_values::{UnitTags, UnitType};

use crate::failure::CheckFailure;
use crate::match_play::{self, BaseStarts, MatchPlay, PlayTools};
use crate::pins::CaptureSteps;

/// America's Ranger and the barracks that researches its capture, and the free oil derrick the
/// Ranger takes.
const RANGER: &str = "americainfantryranger";
const BARRACKS: &str = "americabarracks";
const DERRICK: &str = "techoilderrick";
/// The Chinook America's supply center gives, which the play stops, as its deliveries are an
/// income of America's.
const CHINOOK: &str = "americavehiclechinook";

/// The actions the play orders, and the tag the Ranger holds while its player holds the research.
const RESEARCH: &str = "research_upgrade_infantrycapturebuilding";
const CAPTURE: &str = "capture_americainfantryranger";
const RESEARCHED: &str = "upgrade_infantrycapturebuilding_held";

/// America's slot in the play's match.
const AMERICA: u32 = 0;

/// The capture play on Tournament Desert (09-zero-hour.md, A special ability is a cast;
/// 04-capabilities/interaction.md, A capture is an effect): player 1, America, and player 2, China,
/// each from its base start, ordered nothing but the play's orders. America's Ranger, ordered to
/// capture the free oil derrick nearest America's start, does not, as its player lacks the
/// research; its barracks researches the capture, whose countdown, paused till then, starts with it
/// (04-capabilities/actions.md, A recharge may name its actions), and the Ranger, ordered once it
/// is ready, takes the derrick for America, which pays its capture's bonus in the capture's tick
/// and its deposit a period later, as no other income of America's runs once the play stops its
/// Chinooks (04-capabilities/games.md, Income over time).
#[derive(Debug)]
pub(crate) struct CapturePlay;

/// The slots of the actions the play orders, in their units' command sets.
#[derive(Debug, Clone, Copy)]
struct CaptureSlots {
    research: u8,
    capture: u8,
}

impl CapturePlay {
    /// Plays the capture in a match of `packages` at `rate` ticks a second: its steps, or none,
    /// with each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<CaptureSteps> {
        let slots = CaptureSlots::of(&packages)
            .map_err(|failure| failures.push(failure))
            .ok()?;
        let played = BaseStarts::AMERICA_CHINA.play(packages, rate, tools, |play, _| {
            Self::steps(play, slots, rate)
        });
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, at `rate` ticks a second, from its start's tick, its actions
    /// in `slots`.
    fn steps(
        play: &mut MatchPlay<'_>,
        slots: CaptureSlots,
        rate: NonZeroU32,
    ) -> Result<CaptureSteps, CheckFailure> {
        play.step();
        let chinooks = play.owned(CHINOOK, AMERICA)?;
        let stops: Vec<Order> = (chinooks.iter())
            .map(|&chinook| Order::one(chinook, OrdersDirective::Stop))
            .collect();
        play.order_as(AMERICA, &stops);
        // The second Ranger, as the base start encloses the first in its buildings.
        let [_, ranger, ..] = play.owned(RANGER, AMERICA)?[..] else {
            return Err(CheckFailure::NoStartUnit {
                player_slot: AMERICA,
                unit: RANGER,
            });
        };
        let barracks = play.first_owned(BARRACKS, AMERICA)?;
        let derrick = Self::derrick(play, play.start(1)?)?;
        let capture = OrdersDirective::Slot {
            slot: slots.capture,
            target: ActionTarget::Unit(derrick),
        };
        play.order_as(AMERICA, &[Order::one(ranger, capture)]);
        play.step();
        let refused = play.progress(ranger).in_progress().is_none();
        let research = OrdersDirective::Slot {
            slot: slots.research,
            target: ActionTarget::None,
        };
        play.until(barracks, research, |play| {
            Ok(Self::researched(play, ranger))
        })?;
        // The tick the research came in, the last run; the unpause restarts the capture's
        // countdown as the tick after runs its modifier's start.
        let researched = play.tick().get() - 1;
        play.step();
        let ready = play.times(ranger).slot(slots.capture);
        let ready = ready.ok_or(CheckFailure::NoStep("the Ranger's capture slot"))?;
        let ready = ready.ready_at.get();
        let recharge_ms = (ready - researched) * 1000 / NonZeroU64::from(rate);
        play.step_until("the Ranger's capture ready", |play| {
            play.tick().get() >= ready
        })?;
        let money = MatchUnits::of(play.game()).resource("money");
        let money = money.ok_or(CheckFailure::NoStep("the derrick's money"))?;
        // America's money as the capture's tick starts: each check's is the next tick's start.
        let before = Cell::new(play.money(money));
        let captured = play.until(ranger, capture, |play| {
            let done = play.owner(derrick) == Some(AMERICA);
            if !done {
                before.set(play.money(money));
            }
            Ok(done)
        });
        let captured = captured.is_ok();
        let taken = play.tick().get() - 1;
        let at_capture = play.money(money);
        let bonus = at_capture - before.get();
        play.step_until("the derrick's deposit", |play| {
            play.money(money) != at_capture
        })?;
        let deposit = play.money(money) - at_capture;
        let deposited = play.tick().get() - 1;
        let deposit_ms = (deposited - taken) * 1000 / NonZeroU64::from(rate);
        Ok(CaptureSteps {
            refused,
            recharge_ms,
            captured,
            bonus,
            deposit,
            deposit_ms,
        })
    }

    /// The free oil derrick nearest `start`; a failure when the map holds none.
    fn derrick(play: &MatchPlay<'_>, start: Vec3) -> Result<StableId, CheckFailure> {
        let world = play.game();
        let units = MatchUnits::of(world);
        let derrick = Units::type_named(world, DERRICK).ok_or(CheckFailure::NoType(DERRICK))?;
        let free = units.all().filter(|(_, unit)| {
            unit.get::<UnitType>() == Some(&derrick) && unit.get::<Owner>().is_none()
        });
        let nearest = free.map(|(id, _)| (units.position(id).ground_offset(start).length(), id));
        let nearest = nearest.min().map(|(_, id)| id);
        nearest.ok_or(CheckFailure::NoStep("a free oil derrick"))
    }

    /// Whether `ranger` holds the tag of its player's capture research.
    fn researched(play: &MatchPlay<'_>, ranger: StableId) -> bool {
        let units = MatchUnits::of(play.game());
        let tag = units.tag(RESEARCHED);
        let tags = units.unit(ranger).get::<UnitTags>();
        tag.zip(tags)
            .is_some_and(|(tag, tags)| tags.tags.contains(tag))
    }
}

impl CaptureSlots {
    /// The slots of the play's actions in `packages`; a failure when the mode lacks one.
    fn of(packages: &ModePackages) -> Result<Self, CheckFailure> {
        Ok(Self {
            research: match_play::slot(packages, BARRACKS, RESEARCH)?,
            capture: match_play::slot(packages, RANGER, CAPTURE)?,
        })
    }
}
