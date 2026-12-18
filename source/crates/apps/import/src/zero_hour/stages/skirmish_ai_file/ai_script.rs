use campfire_actions::ActionKind;
use campfire_math::Num;
use serde::Serialize;

use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::map::map_script_list::MapScriptList;
use crate::zero_hour::format::map::map_script_list::map_script::{MapScript, MapScriptCall};
use crate::zero_hour::format::map::map_script_list::script_param::{ParamType, ScriptParam};
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::skirmish_drop_cause::SkirmishDropCause;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::stages::production_import::ImportedAction;
use crate::zero_hour::stages::science_import::ScienceImport;
use crate::zero_hour::stages::skirmish_ai_file::AiNames;

/// A side's scripts, as its data keeps them: those outside a group, then its groups.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct AiScripts {
    pub(crate) scripts: Vec<AiScript>,
    pub(crate) groups: Vec<AiGroup>,
}

/// A group of scripts: its name, whether it is active and a subroutine, and its scripts.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct AiGroup {
    pub(crate) name: String,
    pub(crate) active: bool,
    pub(crate) subroutine: bool,
    pub(crate) scripts: Vec<AiScript>,
}

/// A script: its name, its flags, the levels it runs at, easy, normal and hard, the seconds
/// between two of its evaluations, its conditions as a list of lists, any one of which holds when
/// all of its own hold, its actions, and its actions when its conditions do not hold
/// (skirmish-ai.md, A script keeps its parts and its parameters by type).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct AiScript {
    pub(crate) name: String,
    pub(crate) active: bool,
    pub(crate) one_shot: bool,
    pub(crate) levels: [bool; 3],
    pub(crate) subroutine: bool,
    pub(crate) delay_s: i64,
    pub(crate) conditions: Vec<Vec<AiCall>>,
    pub(crate) actions: Vec<AiCall>,
    pub(crate) actions_false: Vec<AiCall>,
}

/// A condition or an action: its kind, the original's internal name in lower case, and its
/// parameters in order.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct AiCall {
    pub(crate) kind: String,
    pub(crate) params: Vec<AiParam>,
}

/// A parameter as its type converts it: a whole number, a decimal, a flag, a point, a text,
/// either the original's name or the match's, or a name of the match the import made none of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub(crate) enum AiParam {
    Int(i64),
    Decimal(Num),
    Flag(bool),
    Point([Num; 3]),
    Text(String),
    Lost(LostName),
}

/// A name of a unit type, a perk or a research that the import made none of, as the original
/// names it, a table `{ lost = "<name>" }`, so the bot never takes it for a name of the match,
/// which a call would refuse (skirmish-ai.md, A script keeps its parts and its parameters by
/// type).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct LostName {
    pub(crate) lost: String,
}

impl AiScripts {
    /// The scripts of `list`, their names converted by `names`.
    pub(super) fn convert(
        list: &MapScriptList,
        names: &mut AiNames<'_>,
    ) -> Result<Self, ZeroHourError> {
        let scripts = (list.scripts.iter())
            .map(|script| AiScript::convert(script, names))
            .collect::<Result<_, _>>()?;
        let groups = (list.groups.iter())
            .map(|group| {
                Ok(AiGroup {
                    name: names.text(&group.name)?,
                    active: group.active,
                    subroutine: group.subroutine,
                    scripts: (group.scripts.iter())
                        .map(|script| AiScript::convert(script, names))
                        .collect::<Result<_, ZeroHourError>>()?,
                })
            })
            .collect::<Result<_, ZeroHourError>>()?;
        Ok(Self { scripts, groups })
    }
}

impl AiScript {
    /// The script of `script`; an error for a parameter the import does not convert.
    fn convert(script: &MapScript, names: &mut AiNames<'_>) -> Result<Self, ZeroHourError> {
        let mut calls = |calls: &[MapScriptCall]| {
            calls
                .iter()
                .map(|call| AiCall::convert(call, &script.name, names))
                .collect::<Result<Vec<_>, _>>()
        };
        let conditions = (script.conditions.iter())
            .map(|all| calls(all))
            .collect::<Result<_, _>>()?;
        let actions = calls(&script.actions)?;
        let actions_false = calls(&script.actions_false)?;
        Ok(Self {
            name: names.text(&script.name)?,
            active: script.active,
            one_shot: script.one_shot,
            levels: [script.easy, script.normal, script.hard],
            subroutine: script.subroutine,
            delay_s: i64::from(script.delay_s),
            conditions,
            actions,
            actions_false,
        })
    }
}

impl AiCall {
    /// The comparisons, in the order of their numbers (`Parameter::LESS_THAN` to `NOT_EQUAL`).
    const COMPARISONS: [&str; 6] = ["<", "<=", "==", ">=", ">", "!="];

    /// The kinds of the conditions, then of the actions, that the rules package's bot runs,
    /// `packages/zero-hour/scripts/bot.rhai`, whose test finds each there.
    pub(crate) const RUN: [&str; 30] = [
        "condition_true",
        "flag",
        "counter",
        "timer_expired",
        "player_has_credits",
        "player_has_object_comparison",
        "built_by_player",
        "player_has_power",
        "player_has_no_power",
        "player_power_compare_percent",
        "start_position_is",
        "skirmish_player_faction",
        "player_acquired_science",
        "objectlist_addobjecttype",
        "enable_script",
        "disable_script",
        "set_flag",
        "set_counter",
        "increment_counter",
        "set_timer",
        "set_millisecond_timer",
        "set_random_timer",
        "set_random_msec_timer",
        "call_subroutine",
        "skirmish_build_building",
        "ai_player_build_upgrade",
        "no_op",
        "music_set_track",
        "player_enable_base_construction",
        "player_enable_unit_construction",
    ];

    /// The call of `call`, of the script `script`, its kind written down when the bot does not run
    /// it: a whole number of a type whose value is one, a
    /// decimal of a real's, an angle's in radians or a percent's, a comparison's operator, a
    /// boolean's flag, a point's three decimals, an object type's unit type, a science's perk and
    /// an upgrade's modifier, each a lost name, written down, when the import made none of it, and
    /// every other type's text, which names the original's script, team, counter, flag, side or
    /// waypoint, or a list of object types the scripts build; an error for a real that holds no
    /// number, a comparison of no operator and a text that reads as a decimal.
    fn convert(
        call: &MapScriptCall,
        script: &str,
        names: &mut AiNames<'_>,
    ) -> Result<Self, ZeroHourError> {
        let refused = || ZeroHourError::SkirmishParam(script.to_owned());
        let params = call.params.iter().map(|param| {
            let (kind, int, real, text) = match param {
                ScriptParam::Point(point) => {
                    let point = point.map(|axis| game_float::to_num(axis).map_err(|_| refused()));
                    let [x, y, z] = point;
                    return Ok(AiParam::Point([x?, y?, z?]));
                }
                ScriptParam::Value {
                    kind,
                    int,
                    real,
                    text,
                } => (*kind, *int, *real, text),
            };
            Ok(match kind {
                ParamType::Int
                | ParamType::KindOfParam
                | ParamType::Relation
                | ParamType::AiMood
                | ParamType::RadarEventType
                | ParamType::Boundary
                | ParamType::Buildable
                | ParamType::SurfacesAllowed
                | ParamType::ShakeIntensity
                | ParamType::LeftOrRight
                | ParamType::Color => AiParam::Int(i64::from(int)),
                ParamType::Real | ParamType::Angle | ParamType::Percent => {
                    AiParam::Decimal(game_float::to_num(real).map_err(|_| refused())?)
                }
                ParamType::Comparison => {
                    let at = usize::try_from(int).map_err(|_| refused())?;
                    let operator = Self::COMPARISONS.get(at).ok_or_else(refused)?;
                    AiParam::Text((*operator).to_owned())
                }
                ParamType::Boolean => AiParam::Flag(int != 0),
                ParamType::ObjectType => names.object_type(text).map_err(|_| refused())?,
                ParamType::Science => names.science(text),
                ParamType::Upgrade => names.upgrade(text),
                _ => AiParam::Text(names.text(text).map_err(|_| refused())?),
            })
        });
        let params = params.collect::<Result<_, ZeroHourError>>()?;
        let kind = call.kind.to_ascii_lowercase();
        if !Self::RUN.contains(&kind.as_str()) {
            (names.losses).drop(Dropped::of(&kind, SkirmishDropCause::NotRun));
        }
        Ok(Self { kind, params })
    }
}

impl AiNames<'_> {
    /// The unit type of the object type `name`, or, for a name of no object, the name, a list of
    /// object types, an error for one that reads as a decimal; a lost name, written down, for an
    /// object of no unit type.
    fn object_type(&mut self, name: &str) -> Result<AiParam, ZeroHourError> {
        match self.unit_type(name) {
            Ok(kind) => Ok(AiParam::Text(kind.as_str().to_owned())),
            Err(SkirmishDropCause::NoObject) => Ok(AiParam::Text(self.text(name)?)),
            Err(cause) => Ok(self.lost(name, cause)),
        }
    }

    /// The perk of the science `science`; a lost name, written down, for one of no perk.
    fn science(&mut self, science: &str) -> AiParam {
        let perk = ScienceImport::perk_name(science).ok();
        match perk.filter(|perk| self.sources.sciences.perks.contains_key(perk)) {
            Some(perk) => AiParam::Text(perk.as_str().to_owned()),
            None => self.lost(science, SkirmishDropCause::NoPerk),
        }
    }

    /// The modifier of the upgrade `upgrade`, which its research gives and whose action is
    /// `research_<modifier>`; a lost name, written down, for one of no research.
    fn upgrade(&mut self, upgrade: &str) -> AiParam {
        let name = ImportName::latin(upgrade);
        let researched = (name.id(ActionKind::Research.name()).ok())
            .and_then(|id| self.sources.production.actions.get(&id))
            .and_then(ImportedAction::researched);
        match researched {
            Some(modifier) => AiParam::Text(modifier.as_str().to_owned()),
            None => self.lost(upgrade, SkirmishDropCause::NoResearch),
        }
    }

    /// The lost name `name`, which the losses write down by `cause`.
    fn lost(&mut self, name: &str, cause: SkirmishDropCause) -> AiParam {
        self.losses.drop(Dropped::of(name, cause));
        AiParam::Lost(LostName {
            lost: name.to_owned(),
        })
    }
}
