use derive_more::Display;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

/// A time in the match, in ticks from its start: tick `t` starts at time `t` and ends at `t + 1`.
#[must_use]
#[derive(Debug, Display, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct Tick(u64);

/// A length of time in ticks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct Ticks(u64);

impl Tick {
    pub const ZERO: Self = Self(0);
    /// The latest time a match makes, and the most of every count its state holds: 2⁶², which no
    /// match reaches, so no sum of two restored values overflows.
    pub const LIMIT: Self = Self(1 << 62);

    /// The time `tick`: one a state holds is at most `LIMIT`, and a sum of two such, at most
    /// twice it, which a `u64` holds.
    pub const fn new(tick: u64) -> Self {
        Self(tick)
    }

    pub const fn get(self) -> u64 {
        self.0
    }

    /// The time `ticks` after this one. A match never runs long enough to pass `u64::MAX`.
    pub const fn after(self, ticks: Ticks) -> Self {
        Self(self.0.checked_add(ticks.0).expect("tick numbers exhausted"))
    }

    /// The ticks from `earlier` to this time; `None` when `earlier` is later.
    pub const fn since(self, earlier: Self) -> Option<Ticks> {
        match self.0.checked_sub(earlier.0) {
            Some(ticks) => Some(Ticks(ticks)),
            None => None,
        }
    }
}

/// A snapshot or a message is untrusted, so a time past `Tick::LIMIT`, which no match makes,
/// fails to decode, and no state holds one.
impl<'de> Deserialize<'de> for Tick {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let tick = u64::deserialize(deserializer)?;
        if tick > Self::LIMIT.0 {
            return Err(D::Error::custom("a tick past the latest a match makes"));
        }
        Ok(Self(tick))
    }
}

/// As a `Tick`'s: a length past `Ticks::LIMIT` fails to decode.
impl<'de> Deserialize<'de> for Ticks {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let ticks = u64::deserialize(deserializer)?;
        if ticks > Self::LIMIT.0 {
            return Err(D::Error::custom("a length past the longest a match makes"));
        }
        Ok(Self(ticks))
    }
}

impl Ticks {
    pub const ZERO: Self = Self(0);
    pub const ONE: Self = Self(1);
    /// The longest time a match makes: `Tick::LIMIT`'s.
    pub const LIMIT: Self = Self(Tick::LIMIT.0);

    /// A length of `ticks`: one a state holds is at most `LIMIT`, and a sum of two such, at most
    /// twice it, which a `u64` holds.
    pub const fn new(ticks: u64) -> Self {
        Self(ticks)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use campfire_codec::Binary;

    use super::*;

    #[test]
    fn a_time_after_a_length_is_the_sum_and_since_gives_it_back() {
        let (start, length) = (Tick::new(7), Ticks::new(5));
        assert_eq!(start.after(length), Tick::new(12));
        assert_eq!(Tick::new(12).since(start), Some(length));
        assert_eq!(start.since(Tick::new(12)), None);
        assert_eq!(start.after(Ticks::ZERO), start);
        let encoded = Binary::encode(&(Tick::new(300), Ticks::new(300)));
        assert_eq!(encoded, Binary::encode(&(300_u64, 300_u32)));
        assert_eq!(Tick::new(300).to_string(), "300");
        // Two values at the limit sum to 2⁶³, within a `u64`.
        assert_eq!(Tick::LIMIT.after(Ticks::LIMIT), Tick::new(1 << 63));
        // A decoded time or length is at most the limit: 2⁶² decodes, one past it and the
        // largest do not.
        let bytes = |value: u64| Binary::encode(&value);
        let tick = |value| Binary::decode::<Tick>(&bytes(value));
        let ticks = |value| Binary::decode::<Ticks>(&bytes(value));
        assert_eq!(tick(Tick::LIMIT.get()).unwrap(), Tick::LIMIT);
        assert_eq!(ticks(Ticks::LIMIT.get()).unwrap(), Ticks::LIMIT);
        for past in [Tick::LIMIT.get() + 1, u64::MAX] {
            assert!(tick(past).is_err() && ticks(past).is_err());
        }
    }
}
