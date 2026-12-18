//! The data of the skirmish AI's bots, which the import converts from the skirmish scripts and
//! `AIData.ini` (09-zero-hour.md, The skirmish AI runs the original's scripts).

use std::collections::BTreeMap;

use campfire_common::DeclaredName;
use campfire_math::{Num, Rounding};
use campfire_values::PackagePath;
use serde::Serialize;

use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::ai_data_ini::{BuildEntry, HumanAi, SkirmishAi};
use crate::zero_hour::format::ini::object_ini::ini_contain::ContainClass;
use crate::zero_hour::format::ini::object_ini::ini_hole_expose::IniHoleExpose;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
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

/// The skirmish AI's data: the values of its timing, each faction's, by the faction's name, each
/// structure its data names and each supply source, by unit type, the supply sources, the
/// structures a supply dock module gives, which the AI expands to (`AIPlayer::findSupplyCenter`),
/// the garrisons, the structures of a `GarrisonContain`, each by its `ContainMax`, which a team
/// garrisons (`ActionManager::canPlayerGarrison`) and fills a neutral one of, whose riders the bot
/// does not see, the tech buildings, the structures of `KindOf =
/// TECH_BUILDING`, which a script's test of them near its base finds
/// (`evaluateSkirmishPlayerTechBuildingWithinDistancePerimeter`), the tunnels, the structures of a
/// `TunnelContain`, which a team guards from (`AITNGuardMachine`), each special power its
/// scripts name, by the game's name of it, as a script's parameter names it, and each command
/// button its scripts name, by its name, the action it made of each unit type whose command set
/// holds it, as `doTeamUseCommandButtonAbility` has each member that holds it do it
/// (09-zero-hour.md, A command button is its type's action).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SkirmishAiFile {
    pub(crate) values: AiValues,
    pub(crate) factions: BTreeMap<DeclaredName, FactionAi>,
    pub(crate) structures: BTreeMap<DeclaredName, AiStructure>,
    pub(crate) supply_sources: Vec<DeclaredName>,
    pub(crate) garrisons: BTreeMap<DeclaredName, i64>,
    pub(crate) tech_buildings: Vec<DeclaredName>,
    pub(crate) tunnels: Vec<DeclaredName>,
    pub(crate) powers: BTreeMap<String, AiPower>,
    pub(crate) buttons: BTreeMap<String, BTreeMap<DeclaredName, DeclaredName>>,
}

/// A special power, as the AI fires it: the actions each producer's button of it made, in order,
/// the radius of the cursor that aims it, and how the AI picks its point
/// (09-zero-hour.md, A power fires at what the bot sees).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct AiPower {
    pub(crate) actions: Vec<DeclaredName>,
    pub(crate) radius: Num,
    pub(crate) aim: PowerAim,
}

/// How the AI picks a power's point, as `computeSuperweaponTarget` does: at the point of its
/// enemy's most value, at its own base's entrance, as it lays cluster mines, or, for a sneak
/// attack, at the point of its enemy's most value its defenses and its army leave.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PowerAim {
    Value,
    Mines,
    Sneak,
}

/// A structure, as the AI places it: the radius of its bounding circle, which its base's circle,
/// its defenses' spacing and its safety measure by, the angle it is built at in degrees, its
/// `PlacementViewAngle`, whether it is a cash generator, which `buildBySupplies` builds by its
/// supply source towards the base, and the unit type of the hole it leaves as it dies, which its
/// build list's entry holds until the hole rebuilds it, as `processBaseBuilding` takes a GLA hole
/// (09-zero-hour.md, A hole holds its entry).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct AiStructure {
    pub(crate) radius: Num,
    pub(crate) degrees: Num,
    pub(crate) cash_generator: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) hole: Option<DeclaredName>,
}

/// The values of a skirmish AI's timing, as `AIData.ini` gives them, its times in seconds but the
/// time a guard chases a unit it took, in milliseconds.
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
    pub(crate) guard_chase_ms: i64,
}

/// A faction's skirmish AI, of its side's: the side, as a script's faction names it, its resource
/// gatherers at the easy, the normal and the hard level, its base defense, its build list and the
/// circle of its base, its scripts and its groups, its teams, and the priority of its default
/// team, which holds each of its units no other team does, as `Player::getDefaultTeam`, and which
/// a team recruits from only above it (`Team::tryToRecruit`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct FactionAi {
    pub(crate) side: String,
    pub(crate) gatherers: [i64; 3],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) base_defense: Option<DeclaredName>,
    pub(crate) build_list: Vec<BuildSpot>,
    pub(crate) base: BaseCircle,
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

/// The circle of a build list's base, as `AIPlayer::computeCenterAndRadiusOfBase` computes it: its
/// center, the middle of its spots, as an offset from the list's command center on the engine's
/// ground plane; its radius, the farthest spot's distance from the center, each axis apart grown
/// by 0.4 of its structure's radius, in the game's `f32`; and the degrees its ring of defenses,
/// `SkirmishBaseDefenseExtraDistance` beyond it, turns for each unit of a defense's radius, as
/// `buildAIBaseDefenseStructure` spaces two by four of its radii along the ring.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct BaseCircle {
    pub(crate) center: [Num; 2],
    pub(crate) radius: Num,
    pub(crate) defense_degrees: Num,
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
    /// Each structure a name resolved to, as the file's `structures`.
    structures: BTreeMap<DeclaredName, AiStructure>,
    /// Each power a name resolved to, as the file's `powers`.
    powers: BTreeMap<String, AiPower>,
    /// Each command button a name resolved to, as the file's `buttons`.
    buttons: BTreeMap<String, BTreeMap<DeclaredName, DeclaredName>>,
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
        let values = AiValues::of(&sources.rules.ai.skirmish, &sources.rules.ai.human)?;
        let mut names = AiNames {
            sources,
            losses,
            structures: BTreeMap::new(),
            powers: BTreeMap::new(),
            buttons: BTreeMap::new(),
        };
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
            let base_defense = base_defense.and_then(|object| names.listed(object));
            let build_list = BuildSpot::convert(build_list, &mut names)?;
            let base = BaseCircle::of(&build_list, &names.structures, values.defense_distance)?;
            factions.insert(
                faction.name.clone(),
                FactionAi {
                    side: side.clone(),
                    gatherers: info.map_or([0; 3], |info| info.gatherers.map(i64::from)),
                    base_defense,
                    build_list,
                    base,
                    scripts: scripts.scripts,
                    groups: scripts.groups,
                    teams,
                    default_priority,
                },
            );
        }
        let mut supply_sources = Vec::new();
        let mut garrisons = BTreeMap::new();
        let mut tech_buildings = Vec::new();
        let mut tunnels = Vec::new();
        for object in sources.rules.objects.objects() {
            if !object.kinds().holds(ObjectKind::Structure) {
                continue;
            }
            if object.supply().dock.is_some()
                && let Ok(kind) = names.unit_type(&object.name)
            {
                supply_sources.push(kind);
            }
            let tunnel = object
                .contain()
                .is_some_and(|contain| contain.class == ContainClass::Tunnel);
            if let Some(contain) = object.contain().filter(|_| object.garrisons())
                && let Ok(kind) = names.declared(object)
            {
                garrisons.insert(kind, i64::from(contain.capacity));
            }
            let lists = [
                (
                    object.kinds().holds(ObjectKind::TechBuilding),
                    &mut tech_buildings,
                ),
                (tunnel, &mut tunnels),
            ];
            for (listed, list) in lists {
                if listed && let Ok(kind) = names.declared(object) {
                    list.push(kind);
                }
            }
        }
        supply_sources.sort();
        for list in [&mut tech_buildings, &mut tunnels] {
            list.sort();
        }
        Ok(Self {
            values,
            factions,
            structures: names.structures,
            supply_sources,
            garrisons,
            tech_buildings,
            tunnels,
            powers: names.powers,
            buttons: names.buttons,
        })
    }
}

impl BaseCircle {
    /// The circle of `spots`, each structure's radius of `structures`, with its ring
    /// `extra` beyond it; an error for a spot or a radius past the map's extent.
    fn of(
        spots: &[BuildSpot],
        structures: &BTreeMap<DeclaredName, AiStructure>,
        extra: Num,
    ) -> Result<Self, ZeroHourError> {
        let failed = || ZeroHourError::SkirmishValue("Location");
        let Ok(count) = i64::try_from(spots.len()) else {
            return Err(failed());
        };
        if count == 0 {
            return Ok(Self {
                center: [Num::ZERO; 2],
                radius: Num::ZERO,
                defense_degrees: Num::ZERO,
            });
        }
        let mut sum = [Num::ZERO; 2];
        for spot in spots {
            for axis in 0..2 {
                sum[axis] = sum[axis]
                    .checked_add(spot.offset[axis])
                    .ok_or_else(failed)?;
            }
        }
        let center = sum.map(|sum| sum.checked_div_int(count, Rounding::NearestEven));
        let center = [center[0].ok_or_else(failed)?, center[1].ok_or_else(failed)?];
        let mut farthest = 0.0_f32;
        for spot in spots {
            let grown = structures
                .get(&spot.kind)
                .map_or(0.0, |structure| game_float::of_num(structure.radius) * 0.4);
            let [dx, dy] = [0, 1]
                .map(|axis| game_float::of_num(spot.offset[axis] - center[axis]).abs() + grown);
            farthest = farthest.max(dx * dx + dy * dy);
        }
        let radius = farthest.sqrt();
        let ring = radius + game_float::of_num(extra);
        let defense_degrees = (4.0 / ring).to_degrees();
        Ok(Self {
            center,
            radius: game_float::to_num(radius).map_err(|_| failed())?,
            defense_degrees: game_float::to_num(defense_degrees).map_err(|_| failed())?,
        })
    }
}

impl AiValues {
    /// The values `skirmish` and `human`, the guards' of every player, give; an error naming the
    /// first it lacks.
    fn of(skirmish: &SkirmishAi, human: &HumanAi) -> Result<Self, ZeroHourError> {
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
            guard_chase_ms: human
                .chase_ms
                .map(i64::from)
                .ok_or(ZeroHourError::SkirmishValue("GuardChaseUnitsDuration"))?,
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

    /// The unit type of the object `object`, a structure's place kept in `structures`; the cause
    /// when the install defines no such object, or the import made no unit type of it.
    fn unit_type(&mut self, object: &str) -> Result<DeclaredName, SkirmishDropCause> {
        let object =
            (self.sources.rules.objects.named(object)).ok_or(SkirmishDropCause::NoObject)?;
        let kind = self.declared(object)?;
        if object.kinds().holds(ObjectKind::Structure) && !self.structures.contains_key(&kind) {
            let radius = object.geometry().bounding_circle();
            let degrees = object.build().placement_angle.unwrap_or(Num::ZERO);
            let hole = (object.hole_expose())
                .and_then(|_| {
                    (self.sources.rules.objects).named(&IniHoleExpose::hole_of(&object.name))
                })
                .and_then(|hole| self.declared(hole).ok());
            let structure = AiStructure {
                radius: game_float::to_num(radius).map_err(|_| SkirmishDropCause::NoType)?,
                degrees,
                cash_generator: object.kinds().holds(ObjectKind::CashGenerator),
                hole,
            };
            self.structures.insert(kind.clone(), structure);
        }
        Ok(kind)
    }

    /// The unit type `object` imported as, recorded nowhere; an error for an object the import
    /// made no type of.
    fn declared(&self, object: &IniObject) -> Result<DeclaredName, SkirmishDropCause> {
        let name = TypeName::of(object).map_err(|_| SkirmishDropCause::NoType)?;
        if !self.sources.types.holds(name.declared()) {
            return Err(SkirmishDropCause::NoType);
        }
        Ok(name.declared().clone())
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
