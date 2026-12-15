use core::num::NonZeroU32;
use std::env;

use campfire_common::ErrorReport;
use tracing::warn;

use crate::error::VitalsPeriodRefused;

/// The seconds between two of the log's samples of an app's vitals, ten unless
/// `CAMPFIRE_VITALS=<seconds>` sets it, at least one (02-engine-core.md, The log holds a sample
/// each ten seconds).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VitalsPeriod(NonZeroU32);

impl VitalsPeriod {
    /// The variable that sets the period.
    pub const VAR: &'static str = "CAMPFIRE_VITALS";

    pub const DEFAULT: Self = Self(NonZeroU32::new(10).expect("ten is not zero"));

    /// The period `CAMPFIRE_VITALS` sets: the default with no variable, and with one that holds
    /// no period, which it logs, as the log's filters fall back.
    pub fn of_env() -> Self {
        Self::read(env::var(Self::VAR)).unwrap_or_else(|refused| {
            warn!(variable = Self::VAR, error = %ErrorReport::of(&refused), "the variable holds no period, so the default samples");
            Self::DEFAULT
        })
    }

    pub const fn seconds(self) -> NonZeroU32 {
        self.0
    }

    fn read(value: Result<String, env::VarError>) -> Result<Self, VitalsPeriodRefused> {
        match value {
            Err(env::VarError::NotPresent) => Ok(Self::DEFAULT),
            Err(env::VarError::NotUnicode(_)) => Err(VitalsPeriodRefused::NotUnicode),
            Ok(text) => Self::parse(&text),
        }
    }

    pub(crate) fn parse(text: &str) -> Result<Self, VitalsPeriodRefused> {
        text.parse::<NonZeroU32>()
            .map(Self)
            .map_err(|_| VitalsPeriodRefused::NotSeconds(text.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_period_is_whole_seconds_from_one() {
        assert_eq!(VitalsPeriod::parse("1").unwrap().seconds().get(), 1);
        assert_eq!(VitalsPeriod::parse("60").unwrap().seconds().get(), 60);
        for refused in ["0", "", "1.5", "-1", "ten"] {
            assert_eq!(
                VitalsPeriod::parse(refused),
                Err(VitalsPeriodRefused::NotSeconds(refused.to_owned()))
            );
        }
        assert_eq!(
            VitalsPeriod::read(Err(env::VarError::NotPresent)),
            Ok(VitalsPeriod::DEFAULT)
        );
        assert_eq!(
            VitalsPeriod::read(Ok("3".to_owned()))
                .unwrap()
                .seconds()
                .get(),
            3
        );
        assert_eq!(VitalsPeriod::DEFAULT.seconds().get(), 10);
    }
}
