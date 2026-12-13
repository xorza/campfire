use campfire_common::EnumAll;

use crate::zero_hour::format::ini::weapon_bonus::BonusCondition;

/// A strategy center's battle plan, of `BattlePlanStatus` but `PLANSTATUS_NONE`, in its order: the
/// one set of them, by which an array of a plan's own values is sized and indexed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumAll)]
pub(crate) enum BattlePlan {
    Bombardment,
    HoldTheLine,
    SearchAndDestroy,
}

impl BattlePlan {
    /// Its place among the plans, by which an array of them holds its own.
    pub(crate) const fn index(self) -> usize {
        self as usize
    }

    /// The plan a button of the options `numbered`, `OPTION_ONE`, `OPTION_TWO` and `OPTION_THREE`,
    /// chooses: the first it sets, as `BattlePlanUpdate::initiateIntentToDoSpecialPower` tests
    /// them in that order; none for a button of none.
    pub(crate) fn of_options(numbered: [bool; 3]) -> Option<Self> {
        let mut chosen = Self::ALL.into_iter().zip(numbered);
        chosen.find_map(|(plan, set)| set.then_some(plan))
    }

    /// The weapon bonus condition its members hold, `BATTLEPLAN_*`.
    pub(crate) const fn condition(self) -> BonusCondition {
        match self {
            Self::Bombardment => BonusCondition::BattleplanBombardment,
            Self::HoldTheLine => BonusCondition::BattleplanHoldTheLine,
            Self::SearchAndDestroy => BonusCondition::BattleplanSearchAndDestroy,
        }
    }

    /// Its name in the names the import gives it, in lower case.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Bombardment => "bombardment",
            Self::HoldTheLine => "hold_the_line",
            Self::SearchAndDestroy => "search_and_destroy",
        }
    }
}
