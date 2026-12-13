use std::num::NonZeroU32;

use campfire_capabilities::Order;
use campfire_common::Tick;
use campfire_math::{Num, Vec3};
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_sim::StableId;
use campfire_units::GroundPoint;

use crate::failure::CheckFailure;
use crate::match_play::{self, BaseStarts, MatchPlay, PlayTools, PlayWalk};
use crate::pins::AvengerSteps;

/// America's Avenger, its turret's two lasers, and the Comanche it shoots at.
const AVENGER: &str = "americatankavenger";
const LASER_ONE: &str = "weapon_avengerairlaserone_americatankavengerlaserturret";
const LASER_TWO: &str = "weapon_avengerairlasertwo_americatankavengerlaserturret";
const COMANCHE: &str = "americavehiclecomanche";

/// The players' slots in the play's match.
const ONE: u32 = 0;
const TWO: u32 = 1;

/// The share of the way from the middle of the map toward player 2's start the Comanche flies
/// to, within the lasers' reach of 300 of the Avenger there.
const COMANCHE_SHARE: i64 = 8;

/// The Avenger play on Tournament Desert (09-zero-hour.md, A payload's portable structure is a part
/// of its carrier): player 1 and player 2, America both, each from its base start, ordered nothing but the
/// play's orders. Player 1's Avenger drives to the middle of the map and player 2's Comanche flies
/// near it; the Avenger is ordered to attack the Comanche, and its turret's lasers, a payload
/// folded into it, hurt it.
#[derive(Debug)]
pub(crate) struct AvengerPlay;

impl AvengerPlay {
    /// Plays the Avenger in a match of `packages` at `rate` ticks a second: its steps, or none,
    /// with each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<AvengerSteps> {
        let lasers = [LASER_ONE, LASER_TWO]
            .map(|laser| match_play::slot_in(&packages, AVENGER, "weapon", laser));
        let lasers = match lasers {
            [Ok(one), Ok(two)] => [one, two],
            [Err(failure), _] | [_, Err(failure)] => {
                failures.push(failure);
                return None;
            }
        };
        let played = BaseStarts::AMERICA_AMERICA
            .play(packages, rate, tools, |play, _| Self::steps(play, lasers));
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, from its start's tick, the Avenger's lasers in its slots
    /// `lasers`.
    fn steps(play: &mut MatchPlay<'_>, lasers: [u8; 2]) -> Result<AvengerSteps, CheckFailure> {
        play.step();
        let avenger = play.first_owned(AVENGER, ONE)?;
        let comanche = play.first_owned(COMANCHE, TWO)?;
        let (one, two) = (play.start(1)?, play.start(2)?);
        let middle = GroundPoint {
            x: (one.x + two.x) / Num::int(2),
            z: (one.z + two.z) / Num::int(2),
        };
        let toward = |start: Vec3| GroundPoint {
            x: middle.x + (start.x - middle.x) / Num::int(COMANCHE_SHARE),
            z: middle.z + (start.z - middle.z) / Num::int(COMANCHE_SHARE),
        };
        play.walk(&[
            PlayWalk {
                player_slot: ONE,
                unit: avenger,
                to: middle,
            },
            PlayWalk {
                player_slot: TWO,
                unit: comanche,
                to: toward(two),
            },
        ])?;
        let full = play.life(comanche);
        let before = Self::ready(play, avenger, lasers);
        let attack = OrdersDirective::Attack { target: comanche };
        play.order_as(ONE, &[Order::one(avenger, attack)]);
        play.step_until("the Comanche's hurt", |play| play.life(comanche) < full)?;
        let after = Self::ready(play, avenger, lasers);
        Ok(AvengerSteps {
            lasers: before != after,
        })
    }

    /// The ticks the Avenger `avenger`'s lasers, in its slots `lasers`, are ready again at.
    fn ready(play: &MatchPlay<'_>, avenger: StableId, lasers: [u8; 2]) -> [Tick; 2] {
        let times = play.times(avenger);
        lasers.map(|slot| {
            times
                .iter()
                .nth(usize::from(slot))
                .expect("a slot of the Avenger's type")
                .ready_at
        })
    }
}
