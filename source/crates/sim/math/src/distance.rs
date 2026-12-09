use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::num::Num;

/// A length in meters, from 0: a range, a radius, a rule's distance. Its number is checked where
/// it enters, a data field's as it reads, so no code past it tests the sign.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "Num", into = "Num")]
pub struct Distance(Num);

/// A negative number where a distance stands; its text is what a data file's error shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("a distance is a number from 0")]
pub struct NegativeDistance;

impl Distance {
    pub const ZERO: Self = Self(Num::ZERO);

    /// `None` for a negative `meters`.
    pub const fn new(meters: Num) -> Option<Self> {
        if meters.to_bits() < 0 {
            return None;
        }
        Some(Self(meters))
    }

    /// In meters.
    pub const fn get(self) -> Num {
        self.0
    }
}

impl TryFrom<Num> for Distance {
    type Error = NegativeDistance;

    fn try_from(meters: Num) -> Result<Self, NegativeDistance> {
        Self::new(meters).ok_or(NegativeDistance)
    }
}

impl From<Distance> for Num {
    fn from(distance: Distance) -> Self {
        distance.0
    }
}

#[cfg(test)]
mod tests {
    use serde::de::{IntoDeserializer, value};

    use super::*;

    #[test]
    fn a_distance_is_from_0() {
        assert_eq!(Distance::new(Num::ZERO), Some(Distance::ZERO));
        assert_eq!(
            Distance::new(Num::EPSILON).map(Distance::get),
            Some(Num::EPSILON)
        );
        assert_eq!(
            Num::from(Distance::new(Num::EPSILON).unwrap()),
            Num::EPSILON
        );
        assert!(Distance::new(-Num::EPSILON).is_none());
        assert_eq!(Distance::try_from(-Num::EPSILON), Err(NegativeDistance));
        // Read from data, a number past what a `Num` holds fails as every data number does, and
        // a negative one as a distance does.
        let read = |value: i64| {
            Distance::deserialize(IntoDeserializer::<value::Error>::into_deserializer(value))
                .map_err(|error| error.to_string())
        };
        assert_eq!(read(3).map(Distance::get), Ok(Num::int(3)));
        let past = read(1 << 40).unwrap_err();
        assert_eq!(past, "1099511627776 is past what a number holds");
        assert_eq!(read(-1).unwrap_err(), "a distance is a number from 0");
    }
}
