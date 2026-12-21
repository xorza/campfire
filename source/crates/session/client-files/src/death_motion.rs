use campfire_math::Num;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use crate::error::NotPositive;
use crate::model_sink::ModelSink;
use crate::span_s::SpanS;

/// How a unit's drawing moves while its death keeps it: it sinks, or it collapses
/// (12-client.md, A dying look may sink, collapse or fall).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeathMotion {
    Sink(ModelSink),
    Collapse(Collapse),
}

/// A collapse: from a delay the client draws in `delay` seconds after its death, the drawing
/// drops at a speed that grows by `gravity` metres a second each second, and shudders, when it
/// does, as Zero Hour's `StructureCollapseUpdate` collapses a building.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Collapse {
    pub delay: SpanS,
    pub gravity: Num,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shudder: Option<Shudder>,
}

/// A collapse's shudder: each `every` seconds the drawing moves to a place within `distance`
/// metres of its own on each axis of the ground, both above 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Shudder {
    every: Num,
    distance: Num,
}

impl Shudder {
    /// A shudder each `every` seconds within `distance` metres; an error for either none or less.
    pub fn new(every: Num, distance: Num) -> Result<Self, NotPositive> {
        if every <= Num::ZERO || distance <= Num::ZERO {
            return Err(NotPositive);
        }
        Ok(Self { every, distance })
    }

    pub const fn every(self) -> Num {
        self.every
    }

    pub const fn distance(self) -> Num {
        self.distance
    }
}

/// A package's file is untrusted, so a shudder `new` refuses fails to read.
impl<'de> Deserialize<'de> for Shudder {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fields {
            every: Num,
            distance: Num,
        }
        let Fields { every, distance } = Fields::deserialize(deserializer)?;
        Self::new(every, distance).map_err(D::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use campfire_codec::Toml;

    use super::*;

    #[test]
    fn a_collapse_shudders_only_by_a_period_and_a_distance_above_0() {
        let num = |text: &str| text.parse::<Num>().unwrap();
        let shudder = Shudder::new(num("0.125"), num("0.25")).unwrap();
        assert_eq!(
            [shudder.every(), shudder.distance()],
            [num("0.125"), num("0.25")]
        );
        assert_eq!(Shudder::new(num("0"), num("0.25")), Err(NotPositive));
        assert_eq!(Shudder::new(num("0.125"), num("-0.25")), Err(NotPositive));
        // A collapse of no shudder leaves it out, and one of a refused shudder fails to read.
        let collapse = Collapse {
            delay: SpanS::new(num("0.5"), num("1")).unwrap(),
            gravity: num("48"),
            shudder: None,
        };
        let text = Toml::write(&collapse);
        assert!(!text.contains("shudder"), "{text}");
        assert_eq!(Toml::parse::<Collapse>(&text).unwrap(), collapse);
        let shuddering = Collapse {
            shudder: Some(shudder),
            ..collapse
        };
        assert_eq!(
            Toml::parse::<Collapse>(&Toml::write(&shuddering)).unwrap(),
            shuddering
        );
        let refused = "delay = [\"0.5\", \"1\"]\ngravity = \"48\"\nshudder = { every = \"0\", distance = \"1\" }";
        let refused = Toml::parse::<Collapse>(refused).unwrap_err();
        assert_eq!(refused.message(), NotPositive.to_string());
    }
}
