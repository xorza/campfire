use std::collections::BTreeMap;

use campfire_actions::ActionKind;
use campfire_common::DeclaredName;
use campfire_math::Num;
use serde::Serialize;

use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::special_power_ini::Superweapon;
use crate::zero_hour::format::map::map_script_list::MapScriptList;
use crate::zero_hour::format::map::map_script_list::map_script::{MapScript, MapScriptCall};
use crate::zero_hour::format::map::map_script_list::script_kind::{CallKind, ScriptKind};
use crate::zero_hour::format::map::map_script_list::script_param::{ParamType, ScriptParam};
use crate::zero_hour::format::map::team_template::TeamTemplate;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::skirmish_drop_cause::SkirmishDropCause;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::stages::production_import::ImportedAction;
use crate::zero_hour::stages::science_import::ScienceImport;
use crate::zero_hour::stages::skirmish_ai_file::{AiNames, AiPower, PowerAim};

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
/// between two of its evaluations, the team its conditions name, for each instance of which it
/// runs, empty for none, its conditions as a list of lists, any one of which holds when all of its
/// own hold, its actions, and its actions when its conditions do not hold (09-zero-hour.md, A
/// script keeps its parts and its parameters by type).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct AiScript {
    pub(crate) name: String,
    pub(crate) active: bool,
    pub(crate) one_shot: bool,
    pub(crate) levels: [bool; 3],
    pub(crate) subroutine: bool,
    pub(crate) delay_s: i64,
    pub(crate) team: String,
    pub(crate) conditions: Vec<Vec<AiCall>>,
    pub(crate) actions: Vec<AiCall>,
    pub(crate) actions_false: Vec<AiCall>,
}

/// A condition or an action: its kind, and its parameters in order.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct AiCall {
    pub(crate) kind: CallKind,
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
/// which a call would refuse (09-zero-hour.md, A script keeps its parts and its parameters by
/// type).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct LostName {
    pub(crate) lost: String,
}

impl AiScripts {
    /// The scripts of `list`, of the side `owner`, their names converted by `names`.
    pub(super) fn convert(
        list: &MapScriptList,
        owner: &str,
        names: &mut AiNames<'_>,
    ) -> Result<Self, ZeroHourError> {
        let scripts = (list.scripts.iter())
            .map(|script| AiScript::convert(script, owner, names))
            .collect::<Result<_, _>>()?;
        let groups = (list.groups.iter())
            .map(|group| {
                Ok(AiGroup {
                    name: names.text(&group.name)?,
                    active: group.active,
                    subroutine: group.subroutine,
                    scripts: (group.scripts.iter())
                        .map(|script| AiScript::convert(script, owner, names))
                        .collect::<Result<_, ZeroHourError>>()?,
                })
            })
            .collect::<Result<_, ZeroHourError>>()?;
        Ok(Self { scripts, groups })
    }
}

impl AiScript {
    /// The script of `script`, of the side `owner`; an error for a parameter the import does not
    /// convert.
    fn convert(
        script: &MapScript,
        owner: &str,
        names: &mut AiNames<'_>,
    ) -> Result<Self, ZeroHourError> {
        let teams = &names.sources.rules.skirmish.teams;
        let team = names.text(Self::condition_team(script, owner, teams))?;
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
            team,
            conditions,
            actions,
            actions_false,
        })
    }
}

impl AiScript {
    /// The team of `teams` of the side `owner` the conditions of `script` name by a team's
    /// parameter, as `ScriptEngine::checkConditionsForTeamNames` finds it: the first of more than
    /// one instance, else the last of one, or a singleton; empty for none, as a name of no team of
    /// the side is none, `<This Team>` among them.
    fn condition_team<'a>(script: &'a MapScript, owner: &str, teams: &[TeamTemplate]) -> &'a str {
        let mut many = None;
        let mut one = None;
        for param in script
            .conditions
            .iter()
            .flatten()
            .flat_map(|call| &call.params)
        {
            let ScriptParam::Value {
                kind: ParamType::Team,
                text,
                ..
            } = param
            else {
                continue;
            };
            let Some(team) = (teams.iter()).find(|team| team.owner == owner && team.name == *text)
            else {
                continue;
            };
            if team.singleton || team.most_instances < 2 {
                one = Some(text.as_str());
            } else if many.is_none() {
                many = Some(text.as_str());
            }
        }
        many.or(one).unwrap_or_default()
    }
}

impl AiCall {
    /// The kinds of the conditions, then of the actions, that the rules package's bot runs,
    /// `packages/zero-hour/scripts/bot.rhai`, whose test finds each there.
    pub(crate) const RUN: [ScriptKind; 77] = [
        ScriptKind::ConditionTrue,
        ScriptKind::Flag,
        ScriptKind::Counter,
        ScriptKind::TimerExpired,
        ScriptKind::PlayerHasCredits,
        ScriptKind::PlayerHasObjectComparison,
        ScriptKind::BuiltByPlayer,
        ScriptKind::PlayerHasPower,
        ScriptKind::PlayerHasNoPower,
        ScriptKind::PlayerPowerComparePercent,
        ScriptKind::StartPositionIs,
        ScriptKind::SkirmishPlayerFaction,
        ScriptKind::SkirmishSpecialPowerReady,
        ScriptKind::SkirmishFireSpecialPowerAtMostCost,
        ScriptKind::PlayerAcquiredScience,
        ScriptKind::TeamHasUnits,
        ScriptKind::NamedNotDestroyed,
        ScriptKind::SkirmishUnownedFactionUnitExists,
        ScriptKind::TeamDestroyed,
        ScriptKind::TeamInsideAreaPartially,
        ScriptKind::PlayerHasComparisonUnitTypeInTriggerArea,
        ScriptKind::SupplySourceSafe,
        ScriptKind::SkirmishValueInArea,
        ScriptKind::SkirmishTechBuildingWithinDistance,
        ScriptKind::PlayerTriggeredSpecialPower,
        ScriptKind::PlayerCompletedSpecialPower,
        ScriptKind::ObjectlistAddobjecttype,
        ScriptKind::EnableScript,
        ScriptKind::DisableScript,
        ScriptKind::SetFlag,
        ScriptKind::SetCounter,
        ScriptKind::IncrementCounter,
        ScriptKind::SetTimer,
        ScriptKind::SetMillisecondTimer,
        ScriptKind::SetRandomTimer,
        ScriptKind::SetRandomMsecTimer,
        ScriptKind::CallSubroutine,
        ScriptKind::SkirmishBuildBuilding,
        ScriptKind::AiPlayerBuildUpgrade,
        ScriptKind::AiPlayerBuildSupplyCenter,
        ScriptKind::SkirmishBuildStructureFront,
        ScriptKind::SkirmishBuildStructureFlank,
        ScriptKind::SkirmishBuildBaseDefenseFront,
        ScriptKind::SkirmishBuildBaseDefenseFlank,
        ScriptKind::AiPlayerBuildTypeNearestTeam,
        ScriptKind::PlayerGiveMoney,
        ScriptKind::NoOp,
        ScriptKind::MusicSetTrack,
        ScriptKind::PlayerEnableBaseConstruction,
        ScriptKind::PlayerEnableUnitConstruction,
        ScriptKind::BuildTeam,
        ScriptKind::RecruitTeam,
        ScriptKind::TeamGuardArea,
        ScriptKind::TeamAttackArea,
        ScriptKind::TeamHunt,
        ScriptKind::TeamHuntWithCommandButton,
        ScriptKind::TeamStop,
        ScriptKind::TeamStopAndDisband,
        ScriptKind::TeamMergeIntoTeam,
        ScriptKind::TeamAvailableForRecruitment,
        ScriptKind::TeamIncreasePriority,
        ScriptKind::TeamDecreasePriority,
        ScriptKind::TeamExecuteSequentialScript,
        ScriptKind::TeamStopSequentialScript,
        ScriptKind::SkirmishMoveToApproachPath,
        ScriptKind::SkirmishFollowApproachPath,
        ScriptKind::TeamExitAll,
        ScriptKind::TeamEnterNamed,
        ScriptKind::TeamGarrisonNearestBuilding,
        ScriptKind::TeamLoadTransports,
        ScriptKind::TeamCaptureNearestUnownedFactionUnit,
        ScriptKind::TeamMoveTowardsNearestObjectType,
        ScriptKind::TeamGuardInTunnelNetwork,
        ScriptKind::TeamUseCommandbuttonAbility,
        ScriptKind::TeamPartialUseCommandbutton,
        ScriptKind::TeamAllUseCommandbuttonOnNearestObjecttype,
        ScriptKind::SkirmishWaitForCommandbuttonAvailableAll,
    ];

    /// The call of `call`, of the script `script`, its kind written down when the bot does not run
    /// it: a whole number of a type whose value is one, a
    /// decimal of a real's, an angle's in radians or a percent's, a comparison's operator, a
    /// boolean's flag, a point's three decimals, an object type's unit type, a science's perk, an
    /// upgrade's modifier and a special power's own name, whose actions `powers` keeps, each a lost
    /// name, written down, when the import made none of it, a
    /// path's label in lower case, and every other type's text, which names the original's
    /// script, team, counter, flag, side, area or waypoint, or a list of object types the scripts
    /// build; an error for a real that holds no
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
                    let operator = ParamType::COMPARISONS.get(at).ok_or_else(refused)?;
                    AiParam::Text((*operator).to_owned())
                }
                ParamType::Boolean => AiParam::Flag(int != 0),
                ParamType::ObjectType => names.object_type(text).map_err(|_| refused())?,
                ParamType::Science => names.science(text),
                ParamType::SpecialPower => names.power(text)?,
                ParamType::Upgrade => names.upgrade(text),
                ParamType::CommandButton
                | ParamType::CommandButtonAbility
                | ParamType::CommandButtonAllAbilities => names.button(text),
                // (09-zero-hour.md, A path's label is lower case)
                ParamType::WaypointPath | ParamType::SkirmishWaypointPath => AiParam::Text(
                    names
                        .text(text)
                        .map_err(|_| refused())?
                        .to_ascii_lowercase(),
                ),
                _ => AiParam::Text(names.text(text).map_err(|_| refused())?),
            })
        });
        let params = params.collect::<Result<_, ZeroHourError>>()?;
        let kind = call.kind.clone();
        if !kind.known().is_some_and(|known| Self::RUN.contains(&known)) {
            (names.losses).drop(Dropped::of(kind.name(), SkirmishDropCause::NotRun));
        }
        // (09-zero-hour.md, A power completes as its object dies)
        if kind.known() == Some(ScriptKind::PlayerCompletedSpecialPower) {
            for param in &call.params {
                if let ScriptParam::Value {
                    kind: ParamType::SpecialPower,
                    text,
                    ..
                } = param
                    && names.completes(text)
                {
                    (names.losses).drop(Dropped::of(text, SkirmishDropCause::Completes));
                }
            }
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

    /// The power `power`, as the game names it, of the actions its producers' buttons made, which
    /// `powers` keeps with its cursor's radius and its aim; a lost name, written down, for one of
    /// no action; an error for a radius past a `Num`.
    fn power(&mut self, power: &str) -> Result<AiParam, ZeroHourError> {
        let mut actions = (self.sources.production.power_actions())
            .filter(|&(name, _)| name == power)
            .map(|(_, action)| action.clone())
            .collect::<Vec<_>>();
        actions.sort();
        actions.dedup();
        let template = self.sources.rules.powers.named(power);
        let Some(template) = template.filter(|_| !actions.is_empty()) else {
            return Ok(self.lost(power, SkirmishDropCause::NoPower));
        };
        let radius = game_float::to_num(template.cursor_radius)
            .map_err(|_| ZeroHourError::SkirmishParam(power.to_owned()))?;
        let aim = if template.mines {
            PowerAim::Mines
        } else if template.superweapon == Some(Superweapon::SneakAttack) {
            PowerAim::Sneak
        } else {
            PowerAim::Value
        };
        let held = AiPower {
            actions,
            radius,
            aim,
        };
        self.powers.insert(power.to_owned(), held);
        Ok(AiParam::Text(power.to_owned()))
    }

    /// Whether an object's `SpecialPowerCompletionDie` completes the power `power`, as the only
    /// call of `notifyOfCompletedSpecialPower` is that module's.
    fn completes(&self, power: &str) -> bool {
        (self.sources.rules.objects.objects()).any(|object| {
            object
                .completes()
                .iter()
                .any(|completed| completed == power)
        })
    }

    /// The command button `button`, as the game names it, of the action it made of each unit type
    /// whose command set holds it, which `buttons` keeps; a lost name, written down, for one that
    /// made none.
    fn button(&mut self, button: &str) -> AiParam {
        if self.buttons.contains_key(button) {
            return AiParam::Text(button.to_owned());
        }
        let made: BTreeMap<DeclaredName, DeclaredName> = (self.sources.production.panel)
            .made_by(button)
            .map(|(producer, action)| (producer.declared().clone(), action.clone()))
            .collect();
        if made.is_empty() {
            return self.lost(button, SkirmishDropCause::NoButton);
        }
        self.buttons.insert(button.to_owned(), made);
        AiParam::Text(button.to_owned())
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zero_hour::format::ini::object_ini::ObjectIni;
    use crate::zero_hour::loss::import_loss::ImportLoss;
    use crate::zero_hour::loss::loss_log::LossLog;
    use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
    use crate::zero_hour::stages::production_import::ProductionImport;
    use crate::zero_hour::stages::skirmish_ai_file::SkirmishAiSources;
    use crate::zero_hour::stages::skirmish_start::SkirmishStart;
    use crate::zero_hour::types::unit_types::ImportedTypes;

    #[test]
    fn a_completion_test_of_a_power_an_object_completes_is_written_down() {
        // The marker's completion die completes `Strike`, of the case it writes; no object
        // completes `Capture`, nor `strike` of another case, so their tests are kept alone.
        let rules = ZeroHourRules::of_objects(ObjectIni::of(&["Object Marker\n  \
            Behavior = SpecialPowerCompletionDie ModuleTag_01\n    \
            SpecialPowerTemplate = Strike\n  End\nEnd\n"]));
        let start = SkirmishStart {
            factions: Vec::new(),
        };
        let types = ImportedTypes::new(BTreeMap::new());
        let (sciences, production) = (ScienceImport::default(), ProductionImport::default());
        let mut losses = LossLog::default();
        let mut names = AiNames {
            sources: SkirmishAiSources {
                rules: &rules,
                start: &start,
                types: &types,
                sciences: &sciences,
                production: &production,
            },
            losses: &mut losses,
            structures: BTreeMap::new(),
            powers: BTreeMap::new(),
            buttons: BTreeMap::new(),
        };
        let completed = |power: &str| MapScriptCall {
            kind: CallKind::named("PLAYER_COMPLETED_SPECIAL_POWER"),
            params: vec![
                ScriptParam::Value {
                    kind: ParamType::Side,
                    int: 0,
                    real: 0.0,
                    text: "<This Player>".to_owned(),
                },
                ScriptParam::Value {
                    kind: ParamType::SpecialPower,
                    int: 0,
                    real: 0.0,
                    text: power.to_owned(),
                },
            ],
        };
        for power in ["Strike", "Capture", "strike"] {
            let call = AiCall::convert(&completed(power), "Script", &mut names).unwrap();
            assert_eq!(call.kind, ScriptKind::PlayerCompletedSpecialPower.into());
        }
        // Each power is of no action, so lost as well.
        let dropped = |name: &str, cause| ImportLoss::Skirmish(Dropped::of(name, cause));
        assert_eq!(
            losses.losses(),
            [
                dropped("Strike", SkirmishDropCause::NoPower),
                dropped("Strike", SkirmishDropCause::Completes),
                dropped("Capture", SkirmishDropCause::NoPower),
                dropped("strike", SkirmishDropCause::NoPower),
            ]
        );
    }

    #[test]
    fn a_scripts_condition_team_is_the_first_of_many_instances_else_the_last_of_one() {
        // Of `Side`: `Many` and `Also` of 3 instances, `One` of 1 and `Single` a singleton of 5;
        // `Theirs` of 3 another side's.
        let team = |name: &str, owner: &str, most_instances: i32, singleton: bool| TeamTemplate {
            name: name.to_owned(),
            owner: owner.to_owned(),
            most_instances,
            singleton,
            ..TeamTemplate::default()
        };
        let teams = [
            team("Many", "Side", 3, false),
            team("Also", "Side", 3, false),
            team("One", "Side", 1, false),
            team("Single", "Side", 5, true),
            team("Theirs", "Other", 3, false),
        ];
        let param = |kind: ParamType, text: &str| ScriptParam::Value {
            kind,
            int: 0,
            real: 0.0,
            text: text.to_owned(),
        };
        let script = |names: &[&[ScriptParam]]| MapScript {
            name: "Script".to_owned(),
            active: true,
            one_shot: false,
            easy: true,
            normal: true,
            hard: true,
            subroutine: false,
            delay_s: 0,
            conditions: names
                .iter()
                .map(|params| {
                    vec![MapScriptCall {
                        kind: CallKind::named("TEAM_HAS_UNITS"),
                        params: params.to_vec(),
                    }]
                })
                .collect(),
            actions: Vec::new(),
            actions_false: Vec::new(),
            unnamed: None,
        };
        let found = |names: &[&[ScriptParam]]| {
            AiScript::condition_team(&script(names), "Side", &teams).to_owned()
        };
        let named = |name: &str| param(ParamType::Team, name);
        // Of one instance and a singleton, the last; of many and one, the many, in any order and
        // across the OR's terms; of two of many, the first.
        assert_eq!(found(&[&[named("One"), named("Single")]]), "Single");
        assert_eq!(found(&[&[named("Single")], &[named("One")]]), "One");
        assert_eq!(found(&[&[named("One")], &[named("Many")]]), "Many");
        assert_eq!(found(&[&[named("Many"), named("One")]]), "Many");
        assert_eq!(found(&[&[named("Also"), named("Many")]]), "Also");
        // None of the calling team, another side's, an unknown name or a name of no team's
        // parameter.
        assert_eq!(found(&[&[named("<This Team>"), named("Theirs")]]), "");
        assert_eq!(found(&[&[named("Gone")]]), "");
        assert_eq!(found(&[&[param(ParamType::Counter, "Many")]]), "");
        assert_eq!(found(&[]), "");
    }
}
