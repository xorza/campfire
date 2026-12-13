use campfire_math::Num;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

/// An amount from 0 to a positive maximum, such as health or a resource pool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Meter {
    current: Num,
    max: Num,
    /// What regen added beyond whole bits, in parts of a bit as many as the ticks a second; 0
    /// while full or empty.
    carry: u32,
}

impl Meter {
    /// A full meter of `max`; `None` unless `max` is positive.
    pub const fn new(max: Num) -> Option<Self> {
        if max.to_bits() <= 0 {
            return None;
        }
        Some(Self {
            current: max,
            max,
            carry: 0,
        })
    }

    pub const fn current(self) -> Num {
        self.current
    }

    pub const fn max(self) -> Num {
        self.max
    }

    pub const fn is_empty(self) -> bool {
        self.current.to_bits() == 0
    }

    /// Whether it holds its maximum.
    pub const fn is_full(self) -> bool {
        self.current.to_bits() >= self.max.to_bits()
    }

    pub const fn fill(&mut self) {
        self.current = self.max;
        self.settle();
    }

    /// Empties it, its maximum kept.
    pub const fn drain(&mut self) {
        self.current = Num::ZERO;
        self.settle();
    }

    /// Sets the maximum to `max`, which is positive: a rise raises the current amount as much, a
    /// fall keeps it but at most the new maximum.
    pub fn set_max(&mut self, max: Num) {
        assert!(max > Num::ZERO, "a meter's maximum is positive");
        if max > self.max {
            self.current += max - self.max;
        } else {
            self.current = self.current.min(max);
        }
        self.max = max;
        self.settle();
    }

    /// Adds a tick's share of `per_second` at `hz` ticks a second, within 0 and the maximum:
    /// the bits a second divided by `hz`, the remainder carried to the next tick, so `hz` ticks
    /// add exactly `per_second`. At either end the remainder is dropped.
    pub fn regen(&mut self, per_second: Num, hz: u32) {
        let total = i128::from(per_second.to_bits()) + i128::from(self.carry);
        let hz = i128::from(hz);
        let gain = total.div_euclid(hz);
        self.carry = u32::try_from(total.rem_euclid(hz)).expect("a remainder below the rate");
        let current =
            (i128::from(self.current.to_bits()) + gain).clamp(0, i128::from(self.max.to_bits()));
        self.current = Num::from_bits(i64::try_from(current).expect("within the maximum"));
        self.settle();
    }

    /// Adds `amount` within 0 and the maximum, so a negative one takes, down to 0 at the least.
    pub fn add(&mut self, amount: Num) {
        // The amount held is none or more, so only a sum past the largest number overflows.
        self.current = self
            .current
            .checked_add(amount)
            .map_or(self.max, |sum| sum.clamp(Num::ZERO, self.max));
        self.settle();
    }

    /// Takes `amount` within 0 and the maximum, so a negative one adds, up to the maximum; what
    /// it took, negative for what it added.
    pub fn take(&mut self, amount: Num) -> Num {
        let before = self.current;
        // The amount held is none or more, so only a difference past the largest number
        // overflows.
        self.current = self
            .current
            .checked_sub(amount)
            .map_or(self.max, |left| left.clamp(Num::ZERO, self.max));
        self.settle();
        before - self.current
    }

    /// Drops what regen carried once the amount is at either end, as its field says.
    const fn settle(&mut self) {
        if self.current.to_bits() == 0 || self.current.to_bits() == self.max.to_bits() {
            self.carry = 0;
        }
    }

    /// Whether what it carries is what regen at `hz` ticks a second leaves: less than a bit, and
    /// nothing at either end.
    pub const fn is_settled(self, hz: u32) -> bool {
        let ends = self.current.to_bits() == 0 || self.current.to_bits() == self.max.to_bits();
        self.carry < hz && !(ends && self.carry != 0)
    }
}

/// A snapshot is untrusted, so a meter outside 0 to a positive maximum fails to decode.
impl<'de> Deserialize<'de> for Meter {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Debug, Deserialize)]
        struct Fields {
            current: Num,
            max: Num,
            carry: u32,
        }
        let Fields {
            current,
            max,
            carry,
        } = Fields::deserialize(deserializer)?;
        if max <= Num::ZERO || current < Num::ZERO || current > max {
            return Err(D::Error::custom("meter outside 0 to a positive maximum"));
        }
        Ok(Self {
            current,
            max,
            carry,
        })
    }
}

#[cfg(test)]
mod tests;
