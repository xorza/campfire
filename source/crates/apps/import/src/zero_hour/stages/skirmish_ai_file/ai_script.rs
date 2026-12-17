use campfire_math::Num;
use serde::Serialize;

use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::map::map_script_list::MapScriptList;
use crate::zero_hour::format::map::map_script_list::map_script::{MapScript, MapScriptCall};
use crate::zero_hour::format::map::map_script_list::script_param::{ParamType, ScriptParam};
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::skirmish_drop_cause::SkirmishDropCause;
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

/// A parameter as its type converts it: a whole number, a decimal, a flag, a point, or a text,
/// either the original's name or the match's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub(crate) enum AiParam {
    Int(i64),
    Decimal(Num),
    Flag(bool),
    Point([Num; 3]),
    Text(String),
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

    /// The call of `call`, of the script `script`: a whole number of a type whose value is one, a
    /// decimal of a real's, an angle's in radians or a percent's, a comparison's operator, a
    /// boolean's flag, a point's three decimals, an object type's unit type and a science's perk,
    /// each kept as the original's name and written down when the import made none of it, and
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
                ParamType::Science => names.science(text).map_err(|_| refused())?,
                _ => AiParam::Text(names.text(text).map_err(|_| refused())?),
            })
        });
        Ok(Self {
            kind: call.kind.to_ascii_lowercase(),
            params: params.collect::<Result<_, ZeroHourError>>()?,
        })
    }
}

impl AiNames<'_> {
    /// The unit type of the object type `name`, or, for a name of no object, the name, a list of
    /// object types; the original's name, written down, for an object of no unit type. An error
    /// for a name kept that reads as a decimal.
    fn object_type(&mut self, name: &str) -> Result<AiParam, ZeroHourError> {
        match self.unit_type(name) {
            Ok(kind) => return Ok(AiParam::Text(kind.as_str().to_owned())),
            Err(SkirmishDropCause::NoObject) => {}
            Err(cause) => self.losses.drop(Dropped::of(name, cause)),
        }
        Ok(AiParam::Text(self.text(name)?))
    }

    /// The perk of the science `science`; its own name, written down, for one of no perk. An
    /// error for a name kept that reads as a decimal.
    fn science(&mut self, science: &str) -> Result<AiParam, ZeroHourError> {
        let perk = ScienceImport::perk_name(science).ok();
        if let Some(perk) = perk.filter(|perk| self.sources.sciences.perks.contains_key(perk)) {
            return Ok(AiParam::Text(perk.as_str().to_owned()));
        }
        self.losses
            .drop(Dropped::of(science, SkirmishDropCause::NoPerk));
        Ok(AiParam::Text(self.text(science)?))
    }
}
