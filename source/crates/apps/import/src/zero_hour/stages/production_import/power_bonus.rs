use campfire_codec::TomlValue;
use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_values::{FilterData, RelationSet};
use serde::Serialize;

use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::object_ini::ini_weapon_bonus::IniWeaponBonus;
use crate::zero_hour::format::ini::weapon_bonus::BonusCondition;
use crate::zero_hour::loss::power_drop_cause::PowerDropCause;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::production_import::power_level::{self, PowerLevel};

/// A frenzy's cast (other-powers.md, A frenzy is an area's timed modifier): at the point it is
/// cast at, it lands the area of its own level, or of the first of `levels` whose tag its caster
/// holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PowerBonus {
    pub(crate) own: BonusLanding,
    pub(crate) levels: Vec<PowerLevel<BonusLanding>>,
}

/// An area of the type `area` that applies, on each unit it reaches, the modifier `modifier`
/// for `duration_ms`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BonusLanding {
    pub(crate) area: DeclaredName,
    pub(crate) modifier: DeclaredName,
    pub(crate) duration_ms: u64,
}

/// What a frenzy's marker gives in its one pulse: within its range, the allies it affects take
/// its modifier, by its name, for its whole milliseconds.
#[derive(Debug)]
pub(crate) struct BonusPulse {
    pub(crate) range: Num,
    pub(crate) affects: FilterData,
    pub(crate) name: DeclaredName,
    pub(crate) modifier: ImportedModifier,
    pub(crate) duration_ms: u64,
}

impl BonusPulse {
    /// The pulse of `bonus`, its condition's modifier adding to the frenzy's stat what
    /// `GameData.ini`'s bonus of its condition adds to a weapon's damage; `Bonus` for a condition
    /// of no frenzy, a kind of no tag, or a number the engine does not hold.
    pub(crate) fn of(
        rules: &ZeroHourRules,
        bonus: &IniWeaponBonus,
    ) -> Result<Self, PowerDropCause> {
        let condition = bonus.condition.ok_or(PowerDropCause::Bonus)?;
        let level = match condition {
            BonusCondition::FrenzyOne => 0,
            BonusCondition::FrenzyTwo => 1,
            BonusCondition::FrenzyThree => 2,
            _ => return Err(PowerDropCause::Bonus),
        };
        let (named, _) = (BonusCondition::NAMED.iter())
            .find(|(_, held)| *held == condition)
            .expect("each condition is named");
        let name = ImportName::latin(named).declared();
        let name = name.map_err(|_| PowerDropCause::LongName)?;
        let names = &rules.names;
        let required = names.mask_tags(bonus.kinds, false);
        let forbidden = names.mask_tags(bonus.forbidden, true);
        let (Some(required), Some(forbidden)) = (required, forbidden) else {
            return Err(PowerDropCause::Bonus);
        };
        let range = (game_float::to_num(bonus.range).ok()).filter(|&range| range > Num::ZERO);
        let duration_ms = game_time::of_duration(bonus.duration_ms).ok();
        let added = game_float::to_num(rules.game_data.frenzy_damage[level] - 1.0).ok();
        let (Some(range), Some(duration_ms), Some(added)) = (range, duration_ms, added) else {
            return Err(PowerDropCause::Bonus);
        };
        Ok(Self {
            range,
            affects: FilterData {
                relations: RelationSet::Allies,
                tags: required.into_iter().chain(forbidden).collect(),
            },
            name,
            modifier: ImportedModifier::adding([(names.frenzy_damage.clone(), added.into())]),
            duration_ms,
        })
    }
}

/// A listed landing, `{ land = { area, on_hit } }`.
#[derive(Debug, Serialize)]
struct Land<'a> {
    land: LandTable<'a>,
}

#[derive(Debug, Serialize)]
struct LandTable<'a> {
    area: &'a DeclaredName,
    on_hit: [Applied<'a>; 1],
}

/// A listed modifier, `{ modifier = { id, duration_ms } }`.
#[derive(Debug, Serialize)]
struct Applied<'a> {
    modifier: AppliedTable<'a>,
}

#[derive(Debug, Serialize)]
struct AppliedTable<'a> {
    id: &'a DeclaredName,
    duration_ms: u64,
}

impl BonusLanding {
    /// The landing as a list writes it, `[{ land = … }]`.
    fn list(&self) -> TomlValue {
        TomlValue::of(&[Land {
            land: LandTable {
                area: &self.area,
                on_hit: [Applied {
                    modifier: AppliedTable {
                        id: &self.modifier,
                        duration_ms: self.duration_ms,
                    },
                }],
            },
        }])
    }
}

impl PowerBonus {
    /// Its `on_resolve`: its own landing, or the first case of its levels that holds.
    pub(crate) fn on_resolve(&self) -> TomlValue {
        let levels: Vec<_> = (self.levels.iter())
            .map(|level| (&level.tag, level.then.list()))
            .collect();
        power_level::on_resolve(&self.own.list(), &levels)
    }
}
