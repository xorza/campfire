use campfire_common::DeclaredName;
use campfire_values::{Number, Scalar};

use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::error::FloatError;
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::game_data_ini::{SoloBonus, SoloBonuses};
use crate::zero_hour::modifiers::imported_modifier::{ImportedModifier, ImportedStat};
use crate::zero_hour::modifiers::mode_modifiers::{ModeModifiers, ModifierSource};
use crate::zero_hour::rules::rules_names::RulesNames;

/// The player modifier that holds what a difficulty changes of a side's units on a map that
/// declares its players: a person's side, or an AI's (campaign.md, A difficulty's bonuses are a
/// player's modifier).
#[derive(Debug, Clone, Copy)]
pub(crate) struct SoloModifier {
    side: &'static str,
    level: &'static str,
    bonus: SoloBonus,
}

impl SoloModifier {
    /// The names of the levels of difficulty, in their order.
    const LEVELS: [&str; 3] = ["easy", "normal", "hard"];

    /// Those of each side on each level, of `bonuses`.
    fn of(bonuses: &SoloBonuses) -> impl Iterator<Item = Self> {
        let sides = [("person", bonuses.person), ("ai", bonuses.ai)];
        sides.into_iter().flat_map(|(side, bonuses)| {
            let levels = Self::LEVELS.into_iter().zip(bonuses);
            levels.map(move |(level, bonus)| Self { side, level, bonus })
        })
    }

    /// What it changes: the rate of fire of every weapon by its factor less 1, as
    /// `WeaponBonusSet::appendBonuses` adds it, and the most life by the share its factor is past 1.
    fn modifier(self, names: &RulesNames) -> Result<ImportedModifier, FloatError> {
        let number = |added| Number::Value(Scalar::Decimal(added));
        let rate = game_float::less_one(self.bonus.rate_of_fire)?;
        let life = game_float::less_one(self.bonus.health)?;
        let rate = rate.map(|rate| (names.solo_rate.clone(), ImportedStat::Add(number(rate))));
        let life = life.map(|life| (names.life_stat.clone(), ImportedStat::Pct(number(life))));
        Ok(ImportedModifier {
            stats: rate.into_iter().chain(life).collect(),
            ..ImportedModifier::default()
        })
    }

    /// Gives the mode each side's modifier on each level, `solo_<side>_<level>`, of `bonuses`.
    pub(crate) fn declare(
        modifiers: &mut ModeModifiers,
        bonuses: &SoloBonuses,
        names: &RulesNames,
    ) -> Result<(), ZeroHourError> {
        for solo in Self::of(bonuses) {
            let name = DeclaredName::new(&format!("solo_{}_{}", solo.side, solo.level));
            let name = name.expect("a side's level is a declared name");
            let modifier = solo.modifier(names).map_err(|_| ZeroHourError::SoloBonus)?;
            modifiers.insert(ModifierSource::Difficulty, name, modifier)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
