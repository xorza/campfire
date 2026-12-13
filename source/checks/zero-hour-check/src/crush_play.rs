use std::num::NonZeroU32;

use campfire_capabilities::Order;
use campfire_harness::MatchUnits;
use campfire_math::{Num, Vec3};
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_sim::StableId;
use campfire_units::{Body, GroundPoint};

use crate::failure::CheckFailure;
use crate::match_play::{BaseStarts, MatchPlay, PlayTools, PlayWalk, STEP_LIMIT};
use crate::pins::CrushSteps;

/// America's tank that crushes, and GLA's soldiers it drives over.
const CRUSADER: &str = "americatankcrusader";
const REBEL: &str = "glainfantryrebel";

/// The players' slots in the play's match.
const AMERICA: u32 = 0;
const GLA: u32 = 1;

/// The crush play on Tournament Desert (04-capabilities/navigation.md, A crush is the crusher's
/// action; 09-zero-hour.md, The levels become tags; 09-zero-hour.md, The check fells no palm):
/// player 1, America, and player 2, GLA, each from its base start, ordered nothing but the play's
/// orders. GLA's two Rebels walk toward the middle of the starts, and America's Crusader, ordered
/// onto each where it stands, drives over it and crushes it.
#[derive(Debug)]
pub(crate) struct CrushPlay;

impl CrushPlay {
    /// Plays the crush in a match of `packages` at `rate` ticks a second: its steps, or none,
    /// with each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<CrushSteps> {
        let played =
            BaseStarts::AMERICA_GLA.play(packages, rate, tools, |play, _| Self::steps(play));
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, from its start's tick.
    fn steps(play: &mut MatchPlay<'_>) -> Result<CrushSteps, CheckFailure> {
        play.step();
        let no_crusader = CheckFailure::NoStartUnit {
            player_slot: AMERICA,
            unit: CRUSADER,
        };
        let crusader = (play.owned(CRUSADER, AMERICA)?.first().copied()).ok_or(no_crusader)?;
        let rebels = match play.owned(REBEL, GLA)?[..] {
            [one, two, ..] => [one, two],
            _ => {
                return Err(CheckFailure::NoStartUnit {
                    player_slot: GLA,
                    unit: REBEL,
                });
            }
        };
        let (one, two) = (play.start(1)?, play.start(2)?);
        let middle = Vec3::new(
            (one.x + two.x) / Num::int(2),
            Num::ZERO,
            (one.z + two.z) / Num::int(2),
        );
        let to = GroundPoint {
            x: middle.x,
            z: middle.z,
        };
        let walks = rebels.map(|unit| PlayWalk {
            player_slot: GLA,
            unit,
            to,
        });
        play.walk(&walks)?;
        let radius = {
            let units = MatchUnits::of(play.game());
            let body = units.unit(crusader).get::<Body>().copied();
            body.and_then(Body::radius)
                .expect("a Crusader's body is round")
        };
        let mut drive = Drive {
            crusader,
            radius,
            rebels,
            crushed: [false; 2],
        };
        for rebel in rebels {
            if !play.dead(rebel) {
                let at = MatchUnits::of(play.game()).position(rebel);
                drive.onto(play, GroundPoint { x: at.x, z: at.z })?;
            }
        }
        Ok(CrushSteps {
            crushed: drive.crushed,
        })
    }
}

/// The Crusader's drives over the Rebels: the Crusader and its body's radius, the Rebels, and
/// whether each died crushed.
#[derive(Debug)]
struct Drive {
    crusader: StableId,
    radius: Num,
    rebels: [StableId; 2],
    crushed: [bool; 2],
}

impl Drive {
    /// Orders the Crusader onto `to`, then runs ticks until it stands with no destination, at most
    /// `STEP_LIMIT`. Each Rebel that dies on the way is crushed if its center lay within the
    /// Crusader's body as it died, as a crush kills it and a shot from afar does not.
    fn onto(&mut self, play: &mut MatchPlay<'_>, to: GroundPoint) -> Result<(), CheckFailure> {
        let crusader = self.crusader;
        let order = [Order::one(crusader, OrdersDirective::Move { to })];
        play.order_as(AMERICA, &order);
        play.step_until("the Crusader's start", |play| {
            play.destination(crusader).is_some()
        })?;
        let mut alive = self.rebels.map(|rebel| !play.dead(rebel));
        for _ in 0..STEP_LIMIT {
            play.step();
            let units = MatchUnits::of(play.game());
            let at = units.position(crusader);
            for (index, &rebel) in self.rebels.iter().enumerate() {
                if alive[index] && play.dead(rebel) {
                    alive[index] = false;
                    self.crushed[index] = at.within_ground(units.position(rebel), self.radius);
                }
            }
            if play.destination(crusader).is_none() {
                return Ok(());
            }
        }
        Err(CheckFailure::NoStep("the Crusader's drive"))
    }
}
