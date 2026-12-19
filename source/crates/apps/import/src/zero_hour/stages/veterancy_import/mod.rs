use std::collections::{BTreeMap, BTreeSet};

use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_progression::{
    ExperienceData, ExperienceTo, Gives, ShareData, StartData, Thresholds, TrackData,
    TypeTrackData, TypeTracksData,
};
use campfire_stats::Level;
use campfire_values::{Number, Scalar};

use crate::zero_hour::error::{NameError, ZeroHourError};
use crate::zero_hour::format::error::FloatError;
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::game_data_ini::VeterancyBonus;
use crate::zero_hour::format::ini::object_ini::ini_experience::IniExperience;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::object_ini::set_condition::{SetCondition, SetKind};
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::modifiers::imported_modifier::{ImportedModifier, ImportedStat};
use crate::zero_hour::modifiers::mode_modifiers::ModifierSource;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::types::import_names::{NamedType, ProjectileNames};
use crate::zero_hour::types::imported_type::ImportedType;
use crate::zero_hour::types::stores::Stores;

/// The names of the modifiers of a veteran, an elite and a heroic unit, levels 2 to 4 of the
/// track, as `TheVeterancyNames` names the levels.
const LEVEL_MODIFIERS: [&str; 3] = ["veteran", "elite", "heroic"];

/// The import's veterancy (09-zero-hour.md, Veterancy is progression's data): the mode's `level`
/// track `veterancy`, of the commonest thresholds of the trainable types, each level from 2 holding
/// its modifier and none giving a point, and its share, to a hostile killer that has the track, of
/// every death but a site's, as `Object::scoreTheKill` gives none to an ally or the neutral player
/// and none for a victim `UNDER_CONSTRUCTION`. It gives the mode the modifiers of its levels, of
/// `GameData.ini`'s bonuses, each of what it adds to a stat or the share it raises one by; gives
/// each trainable type its entry on the track, of its own thresholds where they are not the track's
/// and the levels its `VeterancyGainCreate` modules start it at, each always or by its science's
/// perk's modifier (04-capabilities/progression.md, A start level by a modifier), and each type its
/// `experience`, its `ExperienceValue` by level, as additions, and writes the trainable objects of
/// thresholds that do not ascend from 0, which gain no level, to the losses.
#[derive(Debug, Default)]
pub(crate) struct VeterancyImport {
    pub(crate) track: Option<(DeclaredName, TrackData)>,
    pub(crate) share: Option<ShareData>,
    /// The sciences the starts need, by their names in the game, whose perks give their
    /// modifiers.
    pub(crate) sciences: BTreeSet<String>,
}

impl VeterancyImport {
    /// Whether a unit of `object`, imported as `imported`, gains levels: one that lives and is
    /// trainable, of thresholds the import converts.
    pub(crate) fn trains(object: &IniObject, imported: &ImportedType) -> bool {
        let experience = object.experience();
        imported.life().is_some() && experience.trainable && Self::thresholds(experience).is_some()
    }

    /// The veterancy of the types of `names`, of the bonuses of `rules`' game data, its stats and
    /// its life its names', each type's track and experience given it in the additions of
    /// `stores`. An error for a bonus of the game data that is no number the engine holds.
    pub(crate) fn of(
        rules: &ZeroHourRules,
        names: &ProjectileNames<'_>,
        stores: &mut Stores,
    ) -> Result<Self, ZeroHourError> {
        let Stores {
            additions,
            modifiers: given,
            losses,
        } = stores;
        let types = names.types();
        let (game_data, names) = (&rules.game_data, &rules.names);
        let mut import = Self::default();
        let mut trained = BTreeMap::<TypeName, (Thresholds, Vec<StartData>)>::new();
        for NamedType {
            name,
            object,
            imported,
        } in types
        {
            if imported.is_projectile() || imported.life().is_none() {
                continue;
            }
            let experience = object.experience();
            if experience.values.iter().any(|&value| value > 0) {
                let values = experience
                    .values
                    .map(|value| Num::int(i64::from(value.max(0))));
                let gives = Gives::ByLevel(values.to_vec());
                additions.type_mut(name).experience = Some(ExperienceData { gives });
            }
            if !experience.trainable {
                continue;
            }
            let Some(thresholds) = Self::thresholds(experience) else {
                losses.drop(ImportLoss::Untrainable(object.name.clone()));
                continue;
            };
            let starts = Self::starts(experience)?;
            let sciences = experience
                .starts
                .iter()
                .filter_map(|start| start.science.clone());
            import.sciences.extend(sciences);
            trained.insert(name.clone(), (thresholds, starts));
        }
        let Some(common) = Self::commonest(trained.values().map(|(thresholds, _)| thresholds))
        else {
            return Ok(import);
        };
        let track = names.veterancy.clone();
        for (name, (thresholds, starts)) in trained {
            let own = (thresholds != common).then_some(thresholds);
            let entry = TypeTrackData {
                levels: own,
                starts,
                ..TypeTrackData::from(track.clone())
            };
            additions.type_mut(&name).tracks = Some(TypeTracksData(vec![entry]));
        }
        let modifiers: Vec<DeclaredName> = LEVEL_MODIFIERS
            .map(|name| DeclaredName::new(name).expect("a modifier's name"))
            .to_vec();
        // A level holds its set condition's tag, as `Object::onVeterancyLevelChanged` sets one
        // and clears the others (09-zero-hour.md, A level holds its set tag).
        let conditions = [
            SetCondition::Veteran,
            SetCondition::Elite,
            SetCondition::Hero,
        ];
        for ((name, bonus), condition) in modifiers.iter().zip(&game_data.veterancy).zip(conditions)
        {
            let mut modifier =
                Self::level(*bonus, names).map_err(|_| ZeroHourError::VeterancyBonus)?;
            let tag = names.set_condition(SetKind::Weapon, condition);
            modifier.tags.push(tag.clone());
            given.insert(ModifierSource::Level, name.clone(), modifier)?;
        }
        // Each gain is times one plus the unit's scale, as `addExperiencePoints` multiplies by
        // the experience scalar (04-capabilities/progression.md, A track may scale its gains).
        let data = TrackData {
            modifiers,
            points: Some(vec![0; 4]),
            scale: Some(names.xp_scale.clone()),
            ..TrackData::new(common, true)
        };
        import.share = Some(ShareData {
            track: track.clone(),
            to: ExperienceTo::Killer {
                killer: names.hostiles.clone(),
            },
            victim: names.built.clone(),
        });
        import.track = Some((track, data));
        Ok(import)
    }

    /// The modifier of the level whose upgrade `upgrade` names, `Upgrade_Veterancy_<LEVEL>` of a
    /// level past regular, as `UpgradeCenter` makes one for each and
    /// `Object::onVeterancyLevelChanged` gives its object the one of its new level
    /// (09-zero-hour.md, A veterancy upgrade is its level's modifier); none for another name, or
    /// for a mode of no track.
    pub(crate) fn level_modifier(&self, upgrade: &str) -> Option<&DeclaredName> {
        let level = upgrade.strip_prefix("Upgrade_Veterancy_")?;
        let at = ["VETERAN", "ELITE", "HEROIC"]
            .iter()
            .position(|&name| name == level)?;
        let (_, track) = self.track.as_ref()?;
        track.modifiers.get(at)
    }

    /// The starts of `experience`'s `VeterancyGainCreate` modules past regular, each at the
    /// engine's level, one past the game's, by the modifier of its science's perk, when it names
    /// one; an error for a science's name past the most a name holds.
    fn starts(experience: &IniExperience) -> Result<Vec<StartData>, NameError> {
        let starts = experience.starts.iter().filter(|start| start.level > 0);
        starts
            .map(|start| {
                let requires = start
                    .science
                    .as_deref()
                    .map(|science| ImportName::latin(science).declared())
                    .transpose()?;
                Ok(StartData {
                    level: Level::new(u32::from(start.level) + 1).expect("a level past regular"),
                    requires,
                })
            })
            .collect()
    }

    /// The thresholds of levels 2 to 4 of `experience`, of a first of 0; none for a list that
    /// does not start at 0 or rise past it in each step, which the engine's tracks do not hold.
    fn thresholds(experience: &IniExperience) -> Option<Thresholds> {
        let [first, rest @ ..] = experience.required;
        if first != 0 {
            return None;
        }
        Thresholds::new(rest.map(|required| Num::int(i64::from(required))))
    }

    /// The thresholds most of `thresholds` are, the least of those as common at a tie; none of
    /// none.
    fn commonest<'a>(thresholds: impl Iterator<Item = &'a Thresholds>) -> Option<Thresholds> {
        let mut counts = BTreeMap::<&[Num], usize>::new();
        for thresholds in thresholds {
            *counts.entry(thresholds.get()).or_default() += 1;
        }
        let most = counts.values().copied().max()?;
        let (common, _) = counts.into_iter().find(|&(_, count)| count == most)?;
        Thresholds::new(common.iter().copied())
    }

    /// The modifier of a level of `bonus`: what it adds to the damage and the rate of fire of
    /// every weapon, its bonus less 1, as `WeaponBonusSet::appendBonuses` adds it, and the share
    /// it raises the most life by, its health bonus less 1, each in the game's `f32`, and none of
    /// a bonus of 1.
    fn level(bonus: VeterancyBonus, names: &RulesNames) -> Result<ImportedModifier, FloatError> {
        let less_one = |factor: f32| -> Result<Option<Number>, FloatError> {
            let added = game_float::to_num(factor - 1.0)?;
            Ok((added != Num::ZERO).then_some(Number::Value(Scalar::Decimal(added))))
        };
        let stats = [
            (
                &names.veterancy_damage,
                less_one(bonus.damage)?.map(ImportedStat::Add),
            ),
            (
                &names.veterancy_rate,
                less_one(bonus.rate_of_fire)?.map(ImportedStat::Add),
            ),
            (
                &names.life_stat,
                less_one(bonus.health)?.map(ImportedStat::Pct),
            ),
        ];
        let stats = stats
            .into_iter()
            .filter_map(|(stat, change)| Some((stat.clone(), change?)));
        Ok(ImportedModifier {
            stats: stats.collect(),
            ..ImportedModifier::default()
        })
    }
}

#[cfg(test)]
mod tests;
