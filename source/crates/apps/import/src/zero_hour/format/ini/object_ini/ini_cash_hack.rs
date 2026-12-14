use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// A `CashHackSpecialPower`, as its lines write it: the money it takes, `MoneyAmount`, 0 by
/// default, and the amounts its player's sciences raise it to, `UpgradeMoneyAmount`, each a
/// science and its amount, of which the first its player holds counts, in the order its lines
/// give them (`CashHackSpecialPower::findAmountToSteal`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct IniCashHack {
    pub(crate) amount: i32,
    pub(crate) upgrades: Vec<CashHackUpgrade>,
}

/// An `UpgradeMoneyAmount` of a cash hack: the money it takes for a player of `science`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CashHackUpgrade {
    pub(crate) science: String,
    pub(crate) amount: i32,
}

impl IniCashHack {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "moneyamount" => self.amount = at.int()?,
            "upgrademoneyamount" => self.upgrades.push(CashHackUpgrade {
                science: at.value()?.to_owned(),
                amount: at.int_at(2)?,
            }),
            _ => return Ok(false),
        }
        Ok(true)
    }
}
