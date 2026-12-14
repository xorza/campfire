use campfire_common::{Tick, Ticks};
use campfire_math::{Distance, Num, Rounding};
use serde::{Deserialize, Serialize};

/// A pulse's swell as the match runs it: the ticks its splash grows over from its first shot, and
/// those it shrinks over before its unit's timed life ends, none for no growth or no shrink
/// (04-capabilities/combat.md, A pulse may swell).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Swell {
    pub grow: Ticks,
    pub shrink: Ticks,
}

/// The share of its whole radius a splash reaches, `part` of `whole`, exactly: at most all of it,
/// and of a `whole` above 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwellShare {
    part: u64,
    whole: u64,
}

impl Swell {
    /// The share of a pulse's rings at `now`, of a pulse whose first shot was due at `start`, of a
    /// unit whose timed life ends at `ends`, if it has one: the least of all of them, the ticks
    /// since `start` of its growth, and the ticks left before `ends` of its shrink, as
    /// `LaserRadiusUpdate::updateRadius` widens its scale by the frames since it was born and
    /// narrows it by those since its decay began, which ends as the beam dies.
    pub(crate) fn share(self, start: Tick, ends: Option<Tick>, now: Tick) -> SwellShare {
        let grown = SwellShare::of(now.since(start).unwrap_or(Ticks::ZERO), self.grow);
        let left = ends.map(|ends| ends.since(now).unwrap_or(Ticks::ZERO));
        let shrunk = left.map_or(SwellShare::WHOLE, |left| SwellShare::of(left, self.shrink));
        grown.min(shrunk)
    }
}

impl SwellShare {
    /// Its part of its whole.
    pub const fn part(self) -> u64 {
        self.part
    }

    /// The whole its part is of, above 0.
    pub const fn whole(self) -> u64 {
        self.whole
    }

    /// The whole radius.
    pub(crate) const WHOLE: Self = Self { part: 1, whole: 1 };

    /// The share `ticks` of `over` reach, all of it at or past `over`, and of an `over` of none.
    const fn of(ticks: Ticks, over: Ticks) -> Self {
        if over.get() == 0 || ticks.get() >= over.get() {
            Self::WHOLE
        } else {
            Self {
                part: ticks.get(),
                whole: over.get(),
            }
        }
    }

    /// The lesser of two shares, compared exactly by their cross products.
    fn min(self, other: Self) -> Self {
        let left = u128::from(self.part) * u128::from(other.whole);
        let right = u128::from(other.part) * u128::from(self.whole);
        if right < left { other } else { self }
    }

    /// Its share of `radius`, rounded down once from the exact product.
    pub(crate) fn of_radius(self, radius: Distance) -> Distance {
        if self == Self::WHOLE {
            return radius;
        }
        let part = i64::try_from(self.part).expect("a share's part is below its whole");
        let whole = i64::try_from(self.whole).expect("a pulse's ticks fit an i64");
        let scaled = radius
            .get()
            .checked_mul_div_int(part, whole, Rounding::Floor);
        let scaled = scaled.expect("a share of at most all of a radius fits");
        Distance::new(scaled).expect("a share of a radius is no less than 0")
    }

    /// The length of which `length` is its share, rounded once to the nearest: `length` of the
    /// whole share, and past every length of none.
    pub(crate) fn unscale(self, length: Num) -> Num {
        if self == Self::WHOLE {
            return length;
        }
        let part = i64::try_from(self.part).expect("a share's part is below its whole");
        let whole = i64::try_from(self.whole).expect("a pulse's ticks fit an i64");
        if part == 0 {
            return Num::MAX;
        }
        (length.checked_mul_div_int(whole, part, Rounding::NearestEven)).unwrap_or(Num::MAX)
    }

    /// Whether it holds what a share does: a `whole` above 0 and a `part` no more than it.
    pub(crate) const fn is_known(self) -> bool {
        self.whole > 0 && self.part <= self.whole
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Particle Cannon's beam at 30 Hz: born at tick 75, it grows over 60 ticks and shrinks
    /// over the last 60 of a life that ends at tick 435; its pulses come every 9 ticks from its
    /// birth. Pulse 0 reaches none of its 44.2 m, pulse 1 at tick 84 9/60 of it, 6.63 m, pulse 7 at
    /// tick 138, 63 ticks on, all of it, pulse 34 at tick 381, 54 ticks before its end, 54/60 of
    /// it, 39.78 m, and pulse 39 at tick 426, 9 ticks before, 9/60 of it again.
    #[test]
    fn a_swell_grows_from_its_first_shot_and_shrinks_before_its_unit_ends() {
        let swell = Swell {
            grow: Ticks::new(60),
            shrink: Ticks::new(60),
        };
        let radius = Distance::new("44.2".parse::<Num>().unwrap()).unwrap();
        let at = |now| {
            let share = swell.share(Tick::new(75), Some(Tick::new(435)), Tick::new(now));
            share.of_radius(radius).get()
        };
        let reach = [75, 84, 138, 381, 426].map(at);
        let expected = ["0", "6.63", "44.2", "39.78", "6.63"].map(|m| m.parse::<Num>().unwrap());
        for (got, expected) in reach.into_iter().zip(expected) {
            assert!(
                (got - expected).abs() <= Num::EPSILON,
                "{got} is not {expected}: 44.2 has no exact fixed point, and the share rounds down once"
            );
        }
        // A ring's fall measures a distance at a share as the whole's: 6.63 m at 9/60 is 44.2 m,
        // and at none, past every length.
        let ninth = swell.share(Tick::new(75), Some(Tick::new(435)), Tick::new(84));
        assert_eq!(ninth.unscale(expected[1]), radius.get());
        let none = swell.share(Tick::new(75), Some(Tick::new(435)), Tick::new(75));
        assert_eq!(none.unscale(Num::ONE), Num::MAX);
        assert_eq!(SwellShare::WHOLE.unscale(Num::ONE), Num::ONE);
        // Of no timed life, it never shrinks; of no growth, it starts whole.
        let lasting = swell.share(Tick::new(75), None, Tick::new(1000));
        assert_eq!(lasting, SwellShare::WHOLE);
        let sudden = Swell {
            grow: Ticks::ZERO,
            shrink: Ticks::new(60),
        };
        assert_eq!(
            sudden.share(Tick::new(75), Some(Tick::new(435)), Tick::new(75)),
            SwellShare::WHOLE
        );
        // Past its end it reaches none.
        let gone = swell.share(Tick::new(75), Some(Tick::new(435)), Tick::new(440));
        assert_eq!(gone.of_radius(radius), Distance::ZERO);
    }
}
