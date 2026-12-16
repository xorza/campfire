use std::num::NonZeroI64;

use campfire_math::{Num, Rounding, Vec3};
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

/// A flight's `lift`: the most its rotors lift and the gravity that pulls it down, each in meters a
/// second squared, by which it climbs and sinks as a point mass (04-capabilities/navigation.md, A
/// flier may climb by lift).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct FlightLift {
    lift: Num,
    gravity: Num,
}

/// A lift's numbers at a tick rate, each in meters a tick squared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LiftPerTick {
    lift: Num,
    gravity: Num,
}

impl FlightLift {
    /// A lift of `lift` against `gravity`; `None` for a gravity not above 0, a lift not above
    /// it, or either past the world's bound.
    pub fn new(lift: Num, gravity: Num) -> Option<Self> {
        let holds = gravity > Num::ZERO && lift > gravity && lift <= Vec3::BOUND;
        holds.then_some(Self { lift, gravity })
    }

    /// The meters a second its flier climbs on the mean `height` meters from rest to rest,
    /// gaining speed by its lift net of gravity and braking by gravity alone, for a flight that
    /// names a climb, as a sortie's: `√(h / 2 (1/n + 1/g))`, or `√(h/2 · n g / (n + g))`, whose
    /// product stays below the bound of a `Num` for a height and a lift within the world's.
    pub fn climb(self, height: Num) -> Num {
        let net = self.lift - self.gravity;
        let harmonic = net
            .checked_mul_div(self.gravity, net + self.gravity, Rounding::NearestEven)
            .expect("a product over a sum of two bounded numbers fits");
        ((height / 2) * harmonic).sqrt()
    }

    /// The rate in meters a tick of a flier `at` a height rising `rate` a tick toward `goal`
    /// after a tick at `hz`, as Zero Hour's `calcLiftToUseAtPt` lifts it and `PhysicsBehavior`
    /// adds gravity: it brakes by its net lift going down and by gravity going up, and takes that
    /// brake within its braking distance, `rate² / brake`, of its goal, else twice the height it
    /// lacks less its rate; the lift it uses is that plus gravity, from 0 to its lift, or, when
    /// it lands `precise`ly, as `ULTRA_ACCURATE`, braking by twice its net lift either way, from
    /// its negative to three times its own.
    pub(crate) fn rate(self, hz: NonZeroI64, at: Num, rate: Num, goal: Num, precise: bool) -> Num {
        let LiftPerTick { lift, gravity } = self.per_tick(hz);
        let net = (lift - gravity).max(Num::ZERO);
        let going_down = rate < Num::ZERO;
        let most = match (precise, going_down) {
            (true, true) => net * 2,
            (true, false) => -(net * 2),
            (false, true) => net,
            (false, false) => -gravity,
        };
        let wanted = if most == Num::ZERO {
            Num::ZERO
        } else {
            let lacks = goal - at;
            // A braking distance past every number is past every height a flier lacks.
            let braking = rate.checked_mul_div(rate, most.abs(), Rounding::NearestEven);
            if braking.is_none_or(|braking| braking > lacks.abs()) {
                most
            } else {
                (lacks - rate) * 2
            }
        };
        let (least, top) = if precise {
            (-lift, lift * 3)
        } else {
            (Num::ZERO, lift)
        };
        let used = (wanted + gravity).clamp(least, top);
        rate + used - gravity
    }

    fn per_tick(self, hz: NonZeroI64) -> LiftPerTick {
        let hz = hz.get();
        let per_tick = |value: Num| {
            value
                .checked_div_int(hz * hz, Rounding::NearestEven)
                .expect("a bounded number a tick squared fits")
        };
        LiftPerTick {
            lift: per_tick(self.lift),
            gravity: per_tick(self.gravity),
        }
    }
}

/// Data is untrusted, so a lift `new` refuses fails to read.
impl<'de> Deserialize<'de> for FlightLift {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fields {
            lift: Num,
            gravity: Num,
        }
        let Fields { lift, gravity } = Fields::deserialize(deserializer)?;
        Self::new(lift, gravity).ok_or_else(|| {
            D::Error::custom(
                "a lift's gravity lies above 0 and its lift above that, to the world's bound",
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hz(hz: i64) -> NonZeroI64 {
        NonZeroI64::new(hz).unwrap()
    }

    #[test]
    fn a_lift_holds_its_numbers_and_climbs_its_mean() {
        let lift = |lift, gravity| FlightLift::new(Num::int(lift), Num::int(gravity));
        assert!(lift(120, 64).is_some());
        for [up, down] in [[64, 64], [10, 64], [120, 0], [120, -1]] {
            assert_eq!(lift(up, down), None);
        }
        assert_eq!(FlightLift::new(Vec3::BOUND + Num::ONE, Num::ONE), None);
        // Net of gravity it gains 3 a second squared, and brakes by 6: over 9 m its mean climb's
        // square is 9 / 2 × 3 × 6 / 9 = 9, so 3 m a second.
        let three = lift(9, 6).unwrap();
        assert_eq!(three.climb(Num::int(9)), Num::int(3));
        assert_eq!(three.climb(Num::ZERO), Num::ZERO);
        // A Helix's 120 against 64 over 100 m: √(100 ÷ 2(1/56 + 1/64)) = √(22,400 ÷ 15) =
        // 38.6436713…, within the roundings of its quotient and its root, a few bits.
        let helix = lift(120, 64).unwrap().climb(Num::int(100));
        let exact: Num = "38.6436713231718".parse().unwrap();
        assert!((helix - exact).abs() <= Num::from_bits(4), "{helix}");
    }

    #[test]
    fn a_lift_climbs_brakes_and_lands_as_the_release_game_lifts() {
        // At 2 ticks a second, a lift of 16 against 8 is 4 and 2 a tick squared, net 2.
        let lift = FlightLift::new(Num::int(16), Num::int(8)).unwrap();
        let rate = |at, rate, goal, precise| {
            lift.rate(hz(2), Num::int(at), Num::int(rate), Num::int(goal), precise)
        };
        // From rest 100 m short it wants 2 × 100 and lifts its whole 4: it rises 4 − 2 = 2.
        assert_eq!(rate(0, 0, 100, false), Num::int(2));
        // Rising 10 a tick 20 m short, its braking distance by gravity, 10² / 2 = 50, passes the
        // 20: it lifts none and gravity slows it to 8.
        assert_eq!(rate(80, 10, 100, false), Num::int(8));
        // Rising 1 a tick 3 m short, its braking distance 1² / 2 short of the 3, it wants
        // 2 × (3 − 1) = 4 and lifts 4 + 2 = 6, its 4 at most: 1 + 4 − 2 = 3.
        assert_eq!(rate(97, 1, 100, false), Num::int(3));
        // At its height, still, it lifts gravity's 2 and stays.
        assert_eq!(rate(100, 0, 100, false), Num::ZERO);
        // Sinking 3 a tick 2 m over its goal, its distance by its net lift, 9 / 2, passes the 2:
        // it brakes by its net 2, lifting 4: −3 + 4 − 2 = −1.
        assert_eq!(rate(102, -3, 100, false), -Num::int(1));
        // Above its goal, still, it wants 2 × −10 and lifts none: gravity's −2.
        assert_eq!(rate(110, 0, 100, false), -Num::int(2));
        // Landing, it may push down by its lift: from rest 10 m up it wants −20, lifts −4 and
        // falls −4 − 2 = −6; sinking 6 a tick 4 m up, past its distance by twice its net, 36 / 4,
        // it brakes by 4, lifting 6: −6 + 6 − 2 = −2.
        assert_eq!(rate(10, 0, 0, true), -Num::int(6));
        assert_eq!(rate(4, -6, 0, true), -Num::int(2));
    }
}
