use std::num::NonZeroU64;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// How many operations scripts may run: in one call, and in each budget's calls of one tick
/// together, as `BudgetOf` gives the budgets. Each player, AI and the mode draw from budgets of
/// their own, so no call can spend what another's needs, and the sum of the budgets is the most one
/// tick's scripts run. The mode's manifest sets them, and each budget holds a whole call: `new` is
/// the one way in, for a literal as for a manifest. The script API's `systems` limit, of the
/// planned `systems` budget, and `generate`, the larger limit of a call of `on_generate`, are
/// planned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "ScriptLimitsData", into = "ScriptLimitsData")]
pub struct ScriptLimits(ScriptLimitsData);

/// The limits as a manifest holds them, unchecked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScriptLimitsData {
    /// At least one: Rhai reads a limit of 0 operations as no limit.
    pub per_call: NonZeroU64,
    /// For the calls each player causes. Each player slot has a budget of this size.
    pub player: u64,
    /// For AI `on_think` calls, and the hooks of sources no player controls.
    pub think: u64,
    /// For the mode's own hooks.
    pub mode: u64,
}

/// Why limits are none a match runs by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum LimitsError {
    #[error("a script budget holds less than a whole call")]
    BudgetUnderCall,
}

impl ScriptLimits {
    /// The chain depth at which a hook fails instead of running: no designed chain of combat
    /// events is that deep, and the damage pass must end within its tick.
    pub(crate) const CHAIN_DEPTH: u8 = 16;

    /// The limits of `data`; an error unless each budget holds a whole call.
    pub const fn new(data: ScriptLimitsData) -> Result<Self, LimitsError> {
        let per_call = data.per_call.get();
        if data.player >= per_call && data.think >= per_call && data.mode >= per_call {
            Ok(Self(data))
        } else {
            Err(LimitsError::BudgetUnderCall)
        }
    }

    pub const fn per_call(self) -> NonZeroU64 {
        self.0.per_call
    }

    pub const fn player(self) -> u64 {
        self.0.player
    }

    pub const fn think(self) -> u64 {
        self.0.think
    }

    pub const fn mode(self) -> u64 {
        self.0.mode
    }
}

/// As `new` checks them, for serde.
impl TryFrom<ScriptLimitsData> for ScriptLimits {
    type Error = LimitsError;

    fn try_from(data: ScriptLimitsData) -> Result<Self, LimitsError> {
        Self::new(data)
    }
}

impl From<ScriptLimits> for ScriptLimitsData {
    fn from(limits: ScriptLimits) -> Self {
        limits.0
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use std::num::NonZeroU64;

    use crate::scripts::script_limits::{LimitsError, ScriptLimits, ScriptLimitsData};

    impl ScriptLimits {
        /// Limits no test's script comes near, but one that spins without end.
        pub const ROOMY: Self = match Self::new(ScriptLimitsData {
            per_call: NonZeroU64::new(10_000).unwrap(),
            player: 100_000,
            think: 100_000,
            mode: 100_000,
        }) {
            Ok(limits) => limits,
            Err(LimitsError::BudgetUnderCall) => panic!("the roomy budgets hold whole calls"),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_are_built_only_of_budgets_that_hold_a_whole_call() {
        let data = |player, think, mode| ScriptLimitsData {
            per_call: NonZeroU64::new(10).unwrap(),
            player,
            think,
            mode,
        };
        // Each budget at its call's 10 is the least that holds, and each a step under is refused.
        let least = ScriptLimits::new(data(10, 10, 10)).unwrap();
        assert_eq!(
            (
                least.per_call().get(),
                least.player(),
                least.think(),
                least.mode()
            ),
            (10, 10, 10, 10)
        );
        assert_eq!(ScriptLimitsData::from(least), data(10, 10, 10));
        for under in [data(9, 10, 10), data(10, 9, 10), data(10, 10, 9)] {
            assert_eq!(ScriptLimits::new(under), Err(LimitsError::BudgetUnderCall));
            assert_eq!(
                ScriptLimits::try_from(under),
                Err(LimitsError::BudgetUnderCall)
            );
        }
    }
}
