use campfire_math::Num;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use crate::error::SwayLookError;

/// How a look sways in the breeze (12-client.md, A drawing sways in the breeze): its
/// top leans toward `toward`, a way on the ground along `x` and `z`, in the world or its
/// drawing's own frame, by its lean plus its swing times the cosine of a phase that runs a turn
/// each `period_s` seconds; each drawing draws its lean, its swing and its pace each a factor
/// from 1 − `spread`/2 to 1 + `spread`/2. A file's look of no way, no period, or a spread from 2
/// up fails to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SwayLook {
    toward: [Num; 2],
    frame: SwayFrame,
    lean: Num,
    swing: Num,
    period_s: Num,
    spread: Num,
}

/// What a sway is made of, unchecked; `SwayLook::new` checks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SwayLookFields {
    pub toward: [Num; 2],
    pub frame: SwayFrame,
    pub lean: Num,
    pub swing: Num,
    pub period_s: Num,
    pub spread: Num,
}

/// The frame a sway's way is in: the world's, which every drawing leans the same way in, or its
/// drawing's own, which turns with its facing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SwayFrame {
    World,
    Own,
}

impl SwayLook {
    /// The sway of `fields`: refused of a way of no length, a period of none or less, or a
    /// spread below 0 or from 2 up, which would draw a factor of none or less.
    pub fn new(fields: SwayLookFields) -> Result<Self, SwayLookError> {
        let SwayLookFields {
            toward,
            frame,
            lean,
            swing,
            period_s,
            spread,
        } = fields;
        if toward == [Num::ZERO; 2] {
            return Err(SwayLookError::Toward);
        }
        if period_s <= Num::ZERO {
            return Err(SwayLookError::Period);
        }
        if spread < Num::ZERO || spread >= Num::int(2) {
            return Err(SwayLookError::Spread);
        }
        Ok(Self {
            toward,
            frame,
            lean,
            swing,
            period_s,
            spread,
        })
    }

    pub const fn toward(&self) -> [Num; 2] {
        self.toward
    }

    pub const fn frame(&self) -> SwayFrame {
        self.frame
    }

    pub const fn lean(&self) -> Num {
        self.lean
    }

    pub const fn swing(&self) -> Num {
        self.swing
    }

    pub const fn period_s(&self) -> Num {
        self.period_s
    }

    pub const fn spread(&self) -> Num {
        self.spread
    }
}

/// A package's file is untrusted, so a sway `new` refuses fails to read.
impl<'de> Deserialize<'de> for SwayLook {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::new(SwayLookFields::deserialize(deserializer)?).map_err(D::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use campfire_codec::Toml;

    #[test]
    fn a_sway_reads_a_way_a_period_and_a_spread_that_hold() {
        let fields = SwayLookFields {
            toward: [Num::ONE, Num::ZERO],
            frame: SwayFrame::Own,
            lean: Num::ONE,
            swing: Num::ONE,
            period_s: Num::int(5),
            spread: Num::ZERO,
        };
        let sway = SwayLook::new(fields).unwrap();
        assert_eq!(sway.period_s(), Num::int(5));
        let text = Toml::write(&sway);
        assert_eq!(Toml::parse::<SwayLook>(&text).unwrap(), sway);
        let refused = |fields| SwayLook::new(fields).unwrap_err();
        let toward = [Num::ZERO; 2];
        assert_eq!(
            refused(SwayLookFields { toward, ..fields }),
            SwayLookError::Toward
        );
        let period_s = Num::ZERO;
        assert_eq!(
            refused(SwayLookFields { period_s, ..fields }),
            SwayLookError::Period
        );
        for spread in [-Num::ONE, Num::int(2)] {
            assert_eq!(
                refused(SwayLookFields { spread, ..fields }),
                SwayLookError::Spread
            );
        }
        let spread = Num::ONE;
        assert_eq!(
            SwayLook::new(SwayLookFields { spread, ..fields })
                .unwrap()
                .spread(),
            spread
        );
        let unread = text.replace("period_s = \"5\"", "period_s = \"0\"");
        assert!(Toml::parse::<SwayLook>(&unread).is_err());
    }
}
