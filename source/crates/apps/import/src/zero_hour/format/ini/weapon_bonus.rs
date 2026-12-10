use campfire_common::EnumAll;

use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// A bonus's condition, of `TheWeaponBonusNames`, in their order, of the game's build, which
/// leaves `ALLOW_DEMORALIZE` out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumAll)]
pub(crate) enum BonusCondition {
    Garrisoned,
    Horde,
    ContinuousFireMean,
    ContinuousFireFast,
    Nationalism,
    PlayerUpgrade,
    DroneSpotting,
    DemoralizedObsolete,
    Enthusiastic,
    Veteran,
    Elite,
    Hero,
    BattleplanBombardment,
    BattleplanHoldTheLine,
    BattleplanSearchAndDestroy,
    Subliminal,
    SoloHumanEasy,
    SoloHumanNormal,
    SoloHumanHard,
    SoloAiEasy,
    SoloAiNormal,
    SoloAiHard,
    TargetFaerieFire,
    Fanaticism,
    FrenzyOne,
    FrenzyTwo,
    FrenzyThree,
}

/// What a bonus changes, of `TheWeaponBonusFieldNames`, in their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumAll)]
pub(crate) enum BonusField {
    Damage,
    Radius,
    Range,
    RateOfFire,
    PreAttack,
}

/// A `WeaponBonus` line, of a weapon or of `GameData.ini`'s set: its condition, its field, and
/// its value, its percent over 100, as `INI::scanPercentToReal` divides it in the game's `f32`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct WeaponBonusLine {
    pub(crate) condition: BonusCondition,
    pub(crate) field: BonusField,
    pub(crate) value: f32,
}

impl BonusCondition {
    /// Each condition by the name the game gives it.
    pub(crate) const NAMED: [(&'static str, Self); Self::ALL.len()] = [
        ("GARRISONED", Self::Garrisoned),
        ("HORDE", Self::Horde),
        ("CONTINUOUS_FIRE_MEAN", Self::ContinuousFireMean),
        ("CONTINUOUS_FIRE_FAST", Self::ContinuousFireFast),
        ("NATIONALISM", Self::Nationalism),
        ("PLAYER_UPGRADE", Self::PlayerUpgrade),
        ("DRONE_SPOTTING", Self::DroneSpotting),
        ("DEMORALIZED_OBSOLETE", Self::DemoralizedObsolete),
        ("ENTHUSIASTIC", Self::Enthusiastic),
        ("VETERAN", Self::Veteran),
        ("ELITE", Self::Elite),
        ("HERO", Self::Hero),
        ("BATTLEPLAN_BOMBARDMENT", Self::BattleplanBombardment),
        ("BATTLEPLAN_HOLDTHELINE", Self::BattleplanHoldTheLine),
        (
            "BATTLEPLAN_SEARCHANDDESTROY",
            Self::BattleplanSearchAndDestroy,
        ),
        ("SUBLIMINAL", Self::Subliminal),
        ("SOLO_HUMAN_EASY", Self::SoloHumanEasy),
        ("SOLO_HUMAN_NORMAL", Self::SoloHumanNormal),
        ("SOLO_HUMAN_HARD", Self::SoloHumanHard),
        ("SOLO_AI_EASY", Self::SoloAiEasy),
        ("SOLO_AI_NORMAL", Self::SoloAiNormal),
        ("SOLO_AI_HARD", Self::SoloAiHard),
        ("TARGET_FAERIE_FIRE", Self::TargetFaerieFire),
        ("FANATICISM", Self::Fanaticism),
        ("FRENZY_ONE", Self::FrenzyOne),
        ("FRENZY_TWO", Self::FrenzyTwo),
        ("FRENZY_THREE", Self::FrenzyThree),
    ];
}

impl BonusField {
    /// Each field by the name the game gives it.
    pub(crate) const NAMED: [(&'static str, Self); Self::ALL.len()] = [
        ("DAMAGE", Self::Damage),
        ("RADIUS", Self::Radius),
        ("RANGE", Self::Range),
        ("RATE_OF_FIRE", Self::RateOfFire),
        ("PRE_ATTACK", Self::PreAttack),
    ];

    /// Its place among the fields, by which a bonus's array of them holds its own.
    pub(crate) const fn index(self) -> usize {
        self as usize
    }
}

impl WeaponBonusLine {
    /// The bonus of the line `at`; an error for a condition or a field the game does not name.
    pub(crate) fn read(at: &IniLine<'_>) -> Result<Self, IniError> {
        Ok(Self {
            condition: at.listed_at(1, &BonusCondition::NAMED)?,
            field: at.listed_at(2, &BonusField::NAMED)?,
            value: at.real_at(3)? / 100.0,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::zero_hour::format::ini::error::IniError;
    use crate::zero_hour::format::ini::ini_text::IniText;
    use crate::zero_hour::format::ini::weapon_bonus::{
        BonusCondition, BonusField, WeaponBonusLine,
    };

    fn read(line: &str) -> Result<WeaponBonusLine, IniError> {
        let text = IniText::of(line.as_bytes());
        let lines = text.lines();
        WeaponBonusLine::read(&lines.iter().next().unwrap())
    }

    #[test]
    fn each_condition_and_each_field_reads_to_its_own_by_its_name_in_either_case() {
        // Each table names every member once, in the game's order, which is the enum's.
        assert_eq!(
            BonusCondition::NAMED.map(|(_, named)| named),
            BonusCondition::ALL
        );
        assert_eq!(BonusField::NAMED.map(|(_, named)| named), BonusField::ALL);
        assert_eq!(BonusField::ALL.map(BonusField::index), [0, 1, 2, 3, 4]);
        for (name, condition) in BonusCondition::NAMED {
            let line = format!("WeaponBonus = {} DAMAGE 150%", name.to_ascii_lowercase());
            let bonus = WeaponBonusLine {
                condition,
                field: BonusField::Damage,
                value: 1.5,
            };
            assert_eq!(read(&line), Ok(bonus), "{name}");
        }
        for (name, field) in BonusField::NAMED {
            let line = format!("WeaponBonus = VETERAN {} 25%", name.to_ascii_lowercase());
            let bonus = WeaponBonusLine {
                condition: BonusCondition::Veteran,
                field,
                value: 0.25,
            };
            assert_eq!(read(&line), Ok(bonus), "{name}");
        }
        // A name of neither list, and a line that ends before its value.
        for (line, error) in [
            (
                "WeaponBonus = BRAVE DAMAGE 150%",
                IniError::NotListed { line: 1 },
            ),
            (
                "WeaponBonus = VETERAN SPEED 150%",
                IniError::NotListed { line: 1 },
            ),
            ("WeaponBonus = VETERAN", IniError::NoValue { line: 1 }),
            ("WeaponBonus", IniError::NoValue { line: 1 }),
        ] {
            assert_eq!(read(line), Err(error), "{line}");
        }
    }
}
