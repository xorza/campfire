use campfire_math::Num;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::error::SpanError;

/// A span of seconds a client draws a time from, written `[least, most]`: the least first, and
/// neither below 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpanS {
    least: Num,
    most: Num,
}

impl SpanS {
    /// The span from `least` to `most` seconds; an error for a least below 0 or past the most.
    pub fn new(least: Num, most: Num) -> Result<Self, SpanError> {
        if least < Num::ZERO {
            return Err(SpanError::Negative);
        }
        if most < least {
            return Err(SpanError::Inverted);
        }
        Ok(Self { least, most })
    }

    pub const fn least(self) -> Num {
        self.least
    }

    pub const fn most(self) -> Num {
        self.most
    }
}

/// As its two ends, which `Deserialize` reads.
impl Serialize for SpanS {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        [self.least, self.most].serialize(serializer)
    }
}

/// A package's file is untrusted, so a span `new` refuses fails to read.
impl<'de> Deserialize<'de> for SpanS {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let [least, most] = <[Num; 2]>::deserialize(deserializer)?;
        Self::new(least, most).map_err(D::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use campfire_codec::Toml;

    use super::*;

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Held {
        span: SpanS,
    }

    #[test]
    fn a_span_runs_from_its_least_to_its_most_of_no_time_below_0() {
        let num = |text: &str| text.parse::<Num>().unwrap();
        let span = SpanS::new(num("0.5"), num("2")).unwrap();
        assert_eq!([span.least(), span.most()], [num("0.5"), num("2")]);
        // A span of one time holds; one below 0, or whose least passes its most, does not.
        assert!(SpanS::new(num("0"), num("0")).is_ok());
        assert_eq!(SpanS::new(num("-0.5"), num("2")), Err(SpanError::Negative));
        assert_eq!(SpanS::new(num("2"), num("0.5")), Err(SpanError::Inverted));
        // It writes as its two ends, and a refused pair fails to read.
        let held = Held { span };
        let text = Toml::write(&held);
        assert_eq!(Toml::parse::<Held>(&text).unwrap(), held);
        let refused = Toml::parse::<Held>("span = [\"2\", \"1\"]").unwrap_err();
        assert_eq!(refused.message(), SpanError::Inverted.to_string());
    }
}
