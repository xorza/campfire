use std::num::NonZeroU32;

use campfire_capabilities::Order;
use campfire_common::Tick;
use campfire_harness::MatchUnits;
use campfire_math::Num;
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_sim::StableId;
use campfire_units::GroundPoint;

use crate::failure::CheckFailure;
use crate::match_play::{self, BaseStarts, MatchPlay, PlayTools};
use crate::pins::BikeSteps;

/// GLA's combat cycle, its Rebel's machine gun, and Jarmen Kell and the Terrorist, who each take
/// a cycle's seat.
const BIKE: &str = "glavehiclecombatbike";
const REBEL_GUN: &str = "weapon_glarebelbikermachinegun_if_r2_clear";
const KELL: &str = "glainfantryjarmenkell";
const TERRORIST: &str = "glainfantryterrorist";

/// GLA's player slot in the play's match.
const GLA: u32 = 1;

/// How far from the cycle the play fires at the ground: within the Rebel's gun's reach of 150.
const AIM: i64 = 50;

/// The combat cycle play on Tournament Desert (04-capabilities/interaction.md, A rider may change
/// its container; 04-capabilities/interaction.md, An empty container may fall; 09-zero-hour.md, A
/// death weapon is a death action): player 1, America, and player 2, GLA, each from its base
/// start, ordered nothing but the play's orders. GLA's first combat cycle, which its Rebel rides
/// from its spawn, fires the Rebel's gun at the ground; the Jarmen Kell nearest the second, as the
/// dense base start may part them, takes its seat, whose Rebel gets off; the Terrorist takes the
/// first's, whose Rebel gets off, and the cycle attacks that Rebel, the Terrorist's suicide killing
/// it and its bomb, which the Terrorist's status sets off, killing the Rebel; then Kell gets off
/// the second, and the cycle falls.
#[derive(Debug)]
pub(crate) struct BikePlay;

impl BikePlay {
    /// Plays the combat cycles in a match of `packages` at `rate` ticks a second: its steps, or
    /// none, with each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<BikeSteps> {
        let gun = match_play::slot_in(&packages, BIKE, "weapon", REBEL_GUN)
            .map_err(|failure| failures.push(failure))
            .ok()?;
        let played =
            BaseStarts::AMERICA_GLA.play(packages, rate, tools, |play, _| Self::steps(play, gun));
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, from its start's tick, the Rebel's gun in the cycle's slot
    /// `gun`.
    fn steps(play: &mut MatchPlay<'_>, gun: u8) -> Result<BikeSteps, CheckFailure> {
        play.step();
        let [first, second, ..] = play.owned(BIKE, GLA)?[..] else {
            return Err(CheckFailure::NoStep("two combat cycles"));
        };
        let seat = MatchUnits::of(play.game()).position(second);
        let kell = play.nearest_owned(
            KELL,
            GLA,
            GroundPoint {
                x: seat.x,
                z: seat.z,
            },
        )?;
        let [Some(rebel), Some(seated)] =
            [first, second].map(|bike| play.riders(bike).first().copied())
        else {
            return Err(CheckFailure::NoStep("a Rebel on each combat cycle"));
        };
        let before = Self::ready(play, first);
        let at = MatchUnits::of(play.game()).position(first);
        let aim = OrdersDirective::AttackGround {
            at: GroundPoint {
                x: at.x + Num::int(AIM),
                z: at.z,
            },
        };
        play.order_as(GLA, &[Order::one(first, aim)]);
        play.step_until("the cycle's shot", |play| {
            Self::ready(play, first) != before
        })?;
        let after = Self::ready(play, first);
        let fired = after.iter().zip(&before).position(|(now, was)| now != was);
        play.order_as(GLA, &[Order::one(first, OrdersDirective::Stop)]);

        play.order_as(
            GLA,
            &[Order::one(kell, OrdersDirective::Enter { target: second })],
        );
        play.step_until("Kell's seat", |play| play.riding(kell))?;
        let changed = play.riders(second) == [kell] && !play.riding(seated);

        let terrorist = play.first_owned(TERRORIST, GLA)?;
        let seat = OrdersDirective::Enter { target: first };
        play.order_as(GLA, &[Order::one(terrorist, seat)]);
        play.step_until("the Terrorist's seat", |play| play.riding(terrorist))?;
        let rebel_off = !play.riding(rebel);
        let blow_up = OrdersDirective::ForceAttack { target: rebel };
        play.order_as(GLA, &[Order::one(first, blow_up)]);
        play.step_until("the Terrorist's suicide", |play| play.dead(first))?;
        let bombed = play.run_until(|play| play.dead(rebel));

        play.order_as(GLA, &[Order::one(second, OrdersDirective::Evacuate)]);
        play.step_until("the empty cycle's fall", |play| play.dead(second))?;
        Ok(BikeSteps {
            rebel_fired: fired == Some(usize::from(gun)),
            changed,
            rebel_off,
            bombed,
            kell_off: !play.riding(kell),
        })
    }

    /// The ticks each slot of `unit` is ready again at.
    fn ready(play: &MatchPlay<'_>, unit: StableId) -> Vec<Tick> {
        play.times(unit).iter().map(|time| time.ready_at).collect()
    }
}
