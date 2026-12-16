use std::time::Duration;

use campfire_client_files::SteerStage;
use campfire_math::Num;
use campfire_units::Facing;

/// A unit's steer as its drawing holds it, of a look that steers, as Zero Hour's
/// `AnimationSteeringUpdate` holds its turn's model condition (02-engine-core.md, A look may
/// steer): the least time it holds a stage; its stage, none while centered, and when it took it;
/// and the facing it last saw its unit at, when it saw that facing change, and which way it turned
/// then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DrawnSteer {
    hold: Duration,
    stage: Option<SteerStage>,
    since: Duration,
    facing: Facing,
    turned: Duration,
    turn: Turn,
}

/// The way a unit turns, as Zero Hour's `PhysicsTurningType`: to its left, counter-clockwise seen
/// from above, to its right, or not at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Turn {
    Left,
    Right,
    Straight,
}

impl DrawnSteer {
    /// The steer of a look that holds each stage `hold`, centered, of a unit seen facing `facing`
    /// at `now`.
    pub(crate) const fn new(hold: Duration, facing: Facing, now: Duration) -> Self {
        Self {
            hold,
            stage: None,
            since: now,
            facing,
            turned: now,
            turn: Turn::Straight,
        }
    }

    /// Its stage once its unit is seen facing `facing` at `now`, of a sim of a tick of `step`: a
    /// facing changed since it was last seen turns it the shorter way round, and one unchanged for
    /// a step since it last changed turns it no more, as the sim turns a unit once a tick. It then
    /// moves on as `AnimationSteeringUpdate::update` moves, once it held its stage its hold, at
    /// once from the center: from the center into a turn's side, from a turn's side back as the
    /// turn ends or reverses, and from its way back to the center once the unit goes straight.
    pub(crate) fn seen(
        &mut self,
        facing: Facing,
        now: Duration,
        step: Duration,
    ) -> Option<SteerStage> {
        if facing == self.facing {
            if now >= self.turned + step {
                self.turn = Turn::Straight;
            }
        } else {
            let mut by = facing.degrees() - self.facing.degrees();
            if by > Num::int(180) {
                by -= Num::int(360);
            } else if by <= Num::int(-180) {
                by += Num::int(360);
            }
            self.turn = if by > Num::ZERO {
                Turn::Left
            } else {
                Turn::Right
            };
            self.facing = facing;
            self.turned = now;
        }
        if self.stage.is_some() && now < self.since + self.hold {
            return self.stage;
        }
        let next = match (self.stage, self.turn) {
            (None, Turn::Left) => Some(SteerStage::CenterToLeft),
            (None, Turn::Right) => Some(SteerStage::CenterToRight),
            (Some(SteerStage::CenterToLeft), Turn::Right | Turn::Straight) => {
                Some(SteerStage::LeftToCenter)
            }
            (Some(SteerStage::CenterToRight), Turn::Left | Turn::Straight) => {
                Some(SteerStage::RightToCenter)
            }
            (Some(SteerStage::LeftToCenter | SteerStage::RightToCenter), Turn::Straight) => None,
            (stage, _) => stage,
        };
        if next != self.stage {
            self.stage = next;
            self.since = now;
        }
        self.stage
    }

    /// Whether it rests, centered with its unit going straight, so that time moves it no more.
    pub(crate) fn rests(&self) -> bool {
        self.stage.is_none() && self.turn == Turn::Straight
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_steer_turns_into_its_side_holds_its_stages_and_centers_once_straight() {
        // A hold of 300 ms and a step of 100 ms. The unit faces 10°, then 20° at 100 ms: a turn
        // left, into its left side at once from the center. At 200 ms it faces 10°, a turn right,
        // but the stage holds until 400 ms, when the turn right takes it back toward the center.
        // Seen again at 600 ms at 10°, it has gone straight since 300 ms, a step after its last
        // change at 200 ms, but holds its way back until 700 ms, when it centers.
        let ms = Duration::from_millis;
        let step = ms(100);
        let facing = |degrees: i64| Facing::of(Num::int(degrees));
        let mut steer = DrawnSteer::new(ms(300), facing(10), ms(0));
        assert_eq!(steer.seen(facing(10), ms(50), step), None);
        assert!(steer.rests());
        assert_eq!(
            steer.seen(facing(20), ms(100), step),
            Some(SteerStage::CenterToLeft)
        );
        assert_eq!(
            steer.seen(facing(10), ms(200), step),
            Some(SteerStage::CenterToLeft)
        );
        assert_eq!(
            steer.seen(facing(10), ms(399), step),
            Some(SteerStage::CenterToLeft)
        );
        assert_eq!(
            steer.seen(facing(10), ms(400), step),
            Some(SteerStage::LeftToCenter)
        );
        assert_eq!(
            steer.seen(facing(10), ms(600), step),
            Some(SteerStage::LeftToCenter)
        );
        assert!(!steer.rests());
        assert_eq!(steer.seen(facing(10), ms(700), step), None);
        assert!(steer.rests());
        // Across 0°: from 355° to 5° turns left, from 5° to 355° right.
        let mut steer = DrawnSteer::new(ms(300), facing(355), ms(0));
        assert_eq!(
            steer.seen(facing(5), ms(100), step),
            Some(SteerStage::CenterToLeft)
        );
        let mut steer = DrawnSteer::new(ms(300), facing(5), ms(0));
        assert_eq!(
            steer.seen(facing(355), ms(100), step),
            Some(SteerStage::CenterToRight)
        );
        // A turn right held past the hold stays in its side; one that reverses goes back.
        assert_eq!(
            steer.seen(facing(345), ms(400), step),
            Some(SteerStage::CenterToRight)
        );
        assert_eq!(
            steer.seen(facing(350), ms(500), step),
            Some(SteerStage::RightToCenter)
        );
        // Its way back waits for straight: a turn left now holds it there.
        assert_eq!(
            steer.seen(facing(360), ms(900), step),
            Some(SteerStage::RightToCenter)
        );
    }
}
