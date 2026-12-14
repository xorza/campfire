use campfire_codec::TomlValue;
use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_values::{AnyOf, FilterData, RelationSet};
use serde::Serialize;

use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::object_ini::ini_grant_stealth::IniGrantStealth;
use crate::zero_hour::format::ini::object_ini::ini_weapon_bonus::IniWeaponBonus;
use crate::zero_hour::format::ini::weapon_bonus::BonusCondition;
use crate::zero_hour::loss::power_drop_cause::PowerDropCause;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::production_import::power_level::{self, PowerLevel};

/// A cast that lands an area of a modifier at the point it is cast at: of its own level, or of the
/// first of `levels` whose tag its caster holds, as a frenzy's (09-zero-hour.md, A frenzy is an
/// area's timed modifier) and a grant's, of no level (09-zero-hour.md, A grant is a modifier of no
/// end).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PowerLanding {
    pub(crate) own: Landing,
    pub(crate) levels: Vec<PowerLevel<Landing>>,
}

/// An area of the type `area` that applies, on each unit it reaches, the modifier `modifier`
/// for `duration_ms`, or for good with none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Landing {
    pub(crate) area: DeclaredName,
    pub(crate) modifier: DeclaredName,
    pub(crate) duration_ms: Option<u64>,
}

/// What a marker gives in its one pulse: within its range, the units any filter of `affects`
/// selects take its modifier, by its name, for its milliseconds, or for good with none.
#[derive(Debug)]
pub(crate) struct LandingPulse {
    pub(crate) range: Num,
    pub(crate) affects: AnyOf<FilterData>,
    pub(crate) name: DeclaredName,
    pub(crate) modifier: ImportedModifier,
    pub(crate) duration_ms: Option<u64>,
}

impl LandingPulse {
    /// The pulse of a frenzy's `bonus`, its condition's modifier adding to the frenzy's stat what
    /// `GameData.ini`'s bonus of its condition adds to a weapon's damage; `Bonus` for a condition
    /// of no frenzy, a kind of no tag, or a number the engine does not hold.
    pub(crate) fn frenzy(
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
            affects: AnyOf::from(FilterData {
                relations: RelationSet::Allies,
                tags: required.into_iter().chain(forbidden).collect(),
            }),
            name,
            modifier: ImportedModifier::adding([(names.frenzy_damage.clone(), added.into())]),
            duration_ms: Some(duration_ms),
        })
    }

    /// The pulse of a stealth's `grant`, at its final radius on the allies of any of its kinds,
    /// which take the tag `stealth_granted` of `names` for good, as `receiveGrant` of no frames
    /// enables a stealth (09-zero-hour.md, A grant is a modifier of no end); `Grant` for a kind of
    /// no tag, or a radius the engine does not hold.
    pub(crate) fn grant(
        names: &RulesNames,
        grant: &IniGrantStealth,
    ) -> Result<Self, PowerDropCause> {
        let range =
            (game_float::to_num(grant.final_radius).ok()).filter(|&range| range > Num::ZERO);
        let tags = names.mask_tags(grant.kinds, false).unwrap_or_default();
        let affects = tags.into_iter().map(|tag| FilterData {
            relations: RelationSet::Allies,
            tags: vec![tag],
        });
        let (Some(range), Some(affects)) = (range, AnyOf::new(affects.collect())) else {
            return Err(PowerDropCause::Grant);
        };
        Ok(Self {
            range,
            affects,
            name: names.stealth_granted.clone(),
            modifier: ImportedModifier::tagged(&names.stealth_granted),
            duration_ms: None,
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
    #[serde(skip_serializing_if = "Option::is_none")]
    duration_ms: Option<u64>,
}

impl Landing {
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

impl PowerLanding {
    /// Its `on_resolve`: its own landing, or the first case of its levels that holds.
    pub(crate) fn on_resolve(&self) -> TomlValue {
        let levels: Vec<_> = (self.levels.iter())
            .map(|level| (&level.tag, level.then.list()))
            .collect();
        power_level::on_resolve(&self.own.list(), &levels)
    }
}
