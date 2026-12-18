//! The data of the skirmish AI's bots, which the import converts from the skirmish scripts and
//! `AIData.ini` (skirmish-ai.md, The skirmish AI runs the original's scripts).

use std::collections::BTreeMap;

use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_values::PackagePath;
use serde::Serialize;

use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::ai_data_ini::{BuildEntry, SkirmishAi};
use crate::zero_hour::format::ini::object_ini::object_kinds::ObjectKind;
use crate::zero_hour::format::map::skirmish_scripts::team_template::TeamTemplate;
use crate::zero_hour::looks::axes;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::loss_log::LossLog;
use crate::zero_hour::loss::skirmish_drop_cause::SkirmishDropCause;
use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::production_import::ProductionImport;
use crate::zero_hour::stages::science_import::ScienceImport;
use crate::zero_hour::stages::skirmish_ai_file::ai_script::{AiGroup, AiScript, AiScripts};
use crate::zero_hour::stages::skirmish_start::SkirmishStart;
use crate::zero_hour::types::unit_types::ImportedTypes;

pub(crate) mod ai_script;

/// The skirmish AI's data: the values of its timing, and each faction's, by the faction's name.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SkirmishAiFile {
    pub(crate) values: AiValues,
    pub(crate) factions: BTreeMap<DeclaredName, FactionAi>,
}

/// The values of a skirmish AI's timing, as `AIData.ini` gives them, its times in seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct AiValues {
    pub(crate) structure_s: Num,
    pub(crate) team_s: Num,
    pub(crate) wealthy: Num,
    pub(crate) poor: Num,
    pub(crate) structures_wealthy_rate: Num,
    pub(crate) structures_poor_rate: Num,
    pub(crate) teams_wealthy_rate: Num,
    pub(crate) teams_poor_rate: Num,
    pub(crate) team_resources_to_start: Num,
    pub(crate) recruit_radius: Num,
    pub(crate) defense_distance: Num,
    pub(crate) supply_safe_radius: Num,
    pub(crate) rebuild_delay_s: i64,
}

/// A faction's skirmish AI, of its side's: the side, as a script's faction names it, its resource
/// gatherers at the easy, the normal and the hard level, its base defense, its build list, its
/// scripts and its groups, its teams, and the priority of its default team, which holds each of
/// its units no other team does, as `Player::getDefaultTeam`, and which a team recruits from only
/// above it (`Team::tryToRecruit`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct FactionAi {
    pub(crate) side: String,
    pub(crate) gatherers: [i64; 3],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) base_defense: Option<DeclaredName>,
    pub(crate) build_list: Vec<BuildSpot>,
    pub(crate) scripts: Vec<AiScript>,
    pub(crate) groups: Vec<AiGroup>,
    pub(crate) teams: Vec<AiTeam>,
    pub(crate) default_priority: i64,
}

/// A structure of a build list: its unit type, its offset from the list's command center, turned
/// as `AISkirmishPlayer::adjustBuildList` turns it, on the engine's ground plane as `axes::ground`
/// lays a point, its own angle in degrees, which is not turned, how many times the bot may build
/// it, none for no bound, and whether it is initially built and built automatically.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct BuildSpot {
    pub(crate) kind: DeclaredName,
    pub(crate) offset: [Num; 2],
    pub(crate) degrees: Num,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) builds: Option<i64>,
    pub(crate) initially_built: bool,
    pub(crate) automatic: bool,
}

/// A team a faction's scripts build: its name, its units, each a unit type with its least and its
/// most, its production's priority, rise and fall, its most instances, the script whose
/// conditions it is built by, the scripts of its life, whether that script's actions run as it is
/// made, whether the AI may recruit its units, its attitude, the frames its units idle as made,
/// the share of its units whose loss destroys it, whether it attacks a common target, and whether
/// the AI trains a unit it lost again (`AIPlayer::selectTeamToReinforce`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct AiTeam {
    pub(crate) name: String,
    pub(crate) units: Vec<AiTeamUnits>,
    pub(crate) priority: i64,
    pub(crate) priority_rise: i64,
    pub(crate) priority_fall: i64,
    pub(crate) most_instances: i64,
    pub(crate) production_condition: String,
    pub(crate) on_create: String,
    pub(crate) on_idle: String,
    pub(crate) on_enemy_sighted: String,
    pub(crate) on_all_clear: String,
    pub(crate) on_unit_destroyed: String,
    pub(crate) on_destroyed: String,
    pub(crate) hooks: Vec<String>,
    pub(crate) executes_actions_on_create: bool,
    pub(crate) recruitable: bool,
    pub(crate) aggressiveness: i64,
    pub(crate) initial_idle_frames: i64,
    pub(crate) destroyed_threshold: Num,
    pub(crate) attack_common_target: bool,
    pub(crate) auto_reinforce: bool,
}

/// A unit type of a team, with the least and the most of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct AiTeamUnits {
    pub(crate) kind: DeclaredName,
    pub(crate) least: i64,
    pub(crate) most: i64,
}

/// What the skirmish AI's data is converted from: the rules, the factions of the start, the unit
/// types the import made, the perks, and the researches.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SkirmishAiSources<'a> {
    pub(crate) rules: &'a ZeroHourRules,
    pub(crate) start: &'a SkirmishStart,
    pub(crate) types: &'a ImportedTypes,
    pub(crate) sciences: &'a ScienceImport,
    pub(crate) production: &'a ProductionImport,
}

/// The names a conversion turns into the match's, and the losses it writes down.
#[derive(Debug)]
pub(crate) struct AiNames<'a> {
    sources: SkirmishAiSources<'a>,
    losses: &'a mut LossLog,
}

impl SkirmishAiFile {
    /// The path of its file in the game's package.
    pub fn path() -> PackagePath {
        PackagePath::parse("data/skirmish_ai.toml").expect("the skirmish AI's path")
    }

    /// The data of `sources`: each faction of a side, the side's information and build list of
    /// `AIData.ini`, and the scripts and the teams of the side `Skirmish<side>`, as a map's
    /// skirmish sides name the factions' scripts; each name it does not convert written down in
    /// `losses`. An error for a value of timing no file gives, and for a script whose number or
    /// text the import does not convert.
    pub(crate) fn convert(
        sources: SkirmishAiSources<'_>,
        losses: &mut LossLog,
    ) -> Result<Self, ZeroHourError> {
        let values = AiValues::of(&sources.rules.ai.skirmish)?;
        let mut names = AiNames { sources, losses };
        let mut factions = BTreeMap::new();
        for faction in &sources.start.factions {
            let Some(side) = &faction.side else {
                continue;
            };
            let ai = &sources.rules.ai;
            let info = ai.sides().get(side);
            let build_list = ai.build_lists.get(side).map_or(&[][..], Vec::as_slice);
            let scripted = format!("Skirmish{side}");
            let scripts = (sources.rules.skirmish.sides.iter())
                .find(|held| held.name == scripted)
                .map(|held| AiScripts::convert(&held.scripts, &scripted, &mut names))
                .transpose()?
                .unwrap_or_default();
            // The default team is `team<player>`, of the template's values when the scripts
            // give it none, as the original makes one for each player.
            let default_team = format!("team{scripted}");
            let mut default_priority = 0;
            let mut teams = Vec::new();
            for team in (sources.rules.skirmish.teams.iter()).filter(|team| team.owner == scripted)
            {
                if team.name == default_team {
                    default_priority = i64::from(team.priority);
                } else {
                    teams.push(AiTeam::convert(team, &mut names)?);
                }
            }
            let base_defense = info.and_then(|info| info.base_defense.as_deref());
            factions.insert(
                faction.name.clone(),
                FactionAi {
                    side: side.clone(),
                    gatherers: info.map_or([0; 3], |info| info.gatherers.map(i64::from)),
                    base_defense: base_defense.and_then(|object| names.listed(object)),
                    build_list: BuildSpot::convert(build_list, &mut names)?,
                    scripts: scripts.scripts,
                    groups: scripts.groups,
                    teams,
                    default_priority,
                },
            );
        }
        Ok(Self { values, factions })
    }
}

impl AiValues {
    /// The values `skirmish` gives; an error naming the first it lacks.
    fn of(skirmish: &SkirmishAi) -> Result<Self, ZeroHourError> {
        let num = |value: Option<f32>, name: &'static str| {
            let value = value.ok_or(ZeroHourError::SkirmishValue(name))?;
            game_float::to_num(value).map_err(|_| ZeroHourError::SkirmishValue(name))
        };
        Ok(Self {
            structure_s: num(skirmish.structure_s, "StructureSeconds")?,
            team_s: num(skirmish.team_s, "TeamSeconds")?,
            wealthy: num(skirmish.wealthy, "Wealthy")?,
            poor: num(skirmish.poor, "Poor")?,
            structures_wealthy_rate: num(
                skirmish.structures_wealthy_rate,
                "StructuresWealthyRate",
            )?,
            structures_poor_rate: num(skirmish.structures_poor_rate, "StructuresPoorRate")?,
            teams_wealthy_rate: num(skirmish.teams_wealthy_rate, "TeamsWealthyRate")?,
            teams_poor_rate: num(skirmish.teams_poor_rate, "TeamsPoorRate")?,
            team_resources_to_start: num(skirmish.team_resources_to_start, "TeamResourcesToStart")?,
            recruit_radius: num(skirmish.recruit_radius, "MaxRecruitRadius")?,
            defense_distance: num(
                skirmish.defense_distance,
                "SkirmishBaseDefenseExtraDistance",
            )?,
            supply_safe_radius: num(skirmish.supply_safe_radius, "SupplyCenterSafeRadius")?,
            rebuild_delay_s: skirmish
                .rebuild_delay_s
                .map(i64::from)
                .ok_or(ZeroHourError::SkirmishValue("RebuildDelayTimeSeconds"))?,
        })
    }
}

impl BuildSpot {
    /// The spots of `list`, each of a unit type, at its offset from the list's last command
    /// center, turned by 135°, as `AISkirmishPlayer::adjustBuildList` turns a list with
    /// `RotateSkirmishBases` off and makes the command center initially built; an entry of no
    /// unit type is dropped and written down. A list of no command center, which the game leaves
    /// where it stands, is none, as no start is its origin.
    fn convert(list: &[BuildEntry], names: &mut AiNames<'_>) -> Result<Vec<Self>, ZeroHourError> {
        let objects = &names.sources.rules.objects;
        let center = list.iter().rev().find(|entry| {
            objects
                .named(&entry.object)
                .is_some_and(|object| object.kinds().holds(ObjectKind::CommandCenter))
        });
        let Some(center) = center else {
            return Ok(Vec::new());
        };
        let number = |value: f32| {
            game_float::to_num(value).map_err(|_| ZeroHourError::SkirmishValue("Location"))
        };
        let [x0, y0] = center.location.map(number);
        let (x0, y0) = (x0?, y0?);
        let mut spots = Vec::new();
        for entry in list {
            let Some(kind) = names.listed(&entry.object) else {
                continue;
            };
            let [x, y] = entry.location.map(number);
            let turned = Self::turned([x? - x0, y? - y0]);
            let offset = axes::ground(turned).ok_or(ZeroHourError::SkirmishValue("Location"))?;
            let initially_built = entry.initially_built || std::ptr::eq(entry, center);
            spots.push(Self {
                kind,
                offset,
                degrees: game_float::to_num(entry.degrees)
                    .map_err(|_| ZeroHourError::SkirmishValue("Angle"))?,
                builds: Self::builds(entry.rebuilds, initially_built),
                initially_built,
                automatic: entry.automatic,
            });
        }
        Ok(spots)
    }

    /// The builds of an entry of `rebuilds`, the game's `UnsignedInt` written as an `Int`, whose
    /// all ones is `UNLIMITED_REBUILDS`, none: as `newMap` adds one to an entry not initially
    /// built, since its first build takes one, and builds an initially built one at once.
    fn builds(rebuilds: i32, initially_built: bool) -> Option<i64> {
        let rebuilds = u32::from_ne_bytes(rebuilds.to_ne_bytes());
        (rebuilds != u32::MAX).then(|| i64::from(rebuilds) + i64::from(!initially_built))
    }

    /// `offset` turned by 135° from `x` towards `y`, each axis rounded once to nearest: as
    /// cos 135° is −1/√2 and sin 135° is 1/√2, `x` becomes −(x + y)/√2 and `y` becomes
    /// (x − y)/√2, each exact sum's bits divided by √2.
    fn turned([x, y]: [Num; 2]) -> [Num; 2] {
        let sum = x.checked_add(y).expect("two offsets of a map's extent add");
        let difference = x
            .checked_sub(y)
            .expect("two offsets of a map's extent subtract");
        [-Self::over_root_2(sum), Self::over_root_2(difference)]
    }

    /// `value` / √2, rounded to nearest: the magnitude of its bits `b` is the root of `b² / 2`,
    /// whose floor is the integer root of `⌊b² / 2⌋`, and which rounds up when `(2r + 1)² ≤ 2b²`,
    /// never a tie, as the root of a half of a square other than 0 is irrational.
    fn over_root_2(value: Num) -> Num {
        let bits = value.to_bits();
        let square = u128::from(bits.unsigned_abs()).pow(2);
        let floor = (square / 2).isqrt();
        let root = if (2 * floor + 1).pow(2) <= 2 * square {
            floor + 1
        } else {
            floor
        };
        let magnitude = i64::try_from(root).expect("a root below its value's bits");
        Num::from_bits(if bits < 0 { -magnitude } else { magnitude })
    }
}

impl AiTeam {
    /// The team of `team`, each unit of no unit type dropped and written down.
    fn convert(team: &TeamTemplate, names: &mut AiNames<'_>) -> Result<Self, ZeroHourError> {
        let units = (team.units.iter())
            .filter_map(|units| {
                Some(AiTeamUnits {
                    kind: names.listed(&units.kind)?,
                    least: i64::from(units.least),
                    most: i64::from(units.most),
                })
            })
            .collect();
        let scripts = &team.scripts;
        Ok(Self {
            name: names.text(&team.name)?,
            units,
            priority: i64::from(team.priority),
            priority_rise: i64::from(team.priority_rise),
            priority_fall: i64::from(team.priority_fall),
            most_instances: i64::from(team.most_instances),
            production_condition: names.text(&team.production_condition)?,
            on_create: names.text(&scripts.on_create)?,
            on_idle: names.text(&scripts.on_idle)?,
            on_enemy_sighted: names.text(&scripts.on_enemy_sighted)?,
            on_all_clear: names.text(&scripts.on_all_clear)?,
            on_unit_destroyed: names.text(&scripts.on_unit_destroyed)?,
            on_destroyed: names.text(&scripts.on_destroyed)?,
            hooks: (scripts.hooks.iter())
                .map(|hook| names.text(hook))
                .collect::<Result<_, _>>()?,
            executes_actions_on_create: team.executes_actions_on_create,
            recruitable: team.recruitable,
            aggressiveness: i64::from(team.aggressiveness),
            initial_idle_frames: i64::from(team.initial_idle_frames),
            destroyed_threshold: game_float::to_num(team.destroyed_threshold)
                .map_err(|_| ZeroHourError::SkirmishParam(team.name.clone()))?,
            attack_common_target: team.attack_common_target,
            auto_reinforce: team.auto_reinforce,
        })
    }
}

impl AiNames<'_> {
    /// The unit type of the object `object`, which a list of the data names, as a build list's
    /// entry or a team's unit; none for an object of none, written down.
    fn listed(&mut self, object: &str) -> Option<DeclaredName> {
        match self.unit_type(object) {
            Ok(kind) => Some(kind),
            Err(cause) => {
                self.losses.drop(Dropped::of(object, cause));
                None
            }
        }
    }

    /// The unit type of the object `object`; the cause when the install defines no such object,
    /// or the import made no unit type of it.
    fn unit_type(&self, object: &str) -> Result<DeclaredName, SkirmishDropCause> {
        let object =
            (self.sources.rules.objects.named(object)).ok_or(SkirmishDropCause::NoObject)?;
        let name = TypeName::of(object).map_err(|_| SkirmishDropCause::NoType)?;
        if self.sources.types.holds(name.declared()) {
            Ok(name.declared().clone())
        } else {
            Err(SkirmishDropCause::NoType)
        }
    }

    /// The text `text` of the original's, as its own name: an error for one that reads as a
    /// decimal, which a bot's data reads as a number.
    fn text(&self, text: &str) -> Result<String, ZeroHourError> {
        if text.parse::<Num>().is_ok() {
            return Err(ZeroHourError::SkirmishParam(text.to_owned()));
        }
        Ok(text.to_owned())
    }
}

#[cfg(test)]
mod tests;
