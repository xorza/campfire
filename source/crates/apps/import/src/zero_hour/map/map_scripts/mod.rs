//! A map's own scripts, which the import converts to the map's data file and the rules package's
//! mode runs (09-zero-hour.md, A map's scripts run as its mode's).

use std::collections::{BTreeMap, BTreeSet};
use std::num::{NonZeroU32, NonZeroU64};
use std::ops::RangeInclusive;

use campfire_common::{DeclaredName, NamedEnum};
use campfire_geometry::Bounds;
use campfire_math::Num;
use campfire_mode::{MapPlayerData, MapPlays, PlacedUnitData};
use campfire_script::{Audience, StateDecl, StateFieldDecl, StateType};
use campfire_values::Relation;
use serde::Serialize;

use crate::zero_hour::error::MapError;
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::fx_list_ini::ShakeKind;
use crate::zero_hour::format::ini::game_data_ini::IniShakes;
use crate::zero_hour::format::ini::object_ini::object_kinds::ObjectKind;
use crate::zero_hour::format::ini::object_ini::set_condition::{SetCondition, SetKind};
use crate::zero_hour::format::map::map_object::MapObject;
use crate::zero_hour::format::map::map_object::object_state::PanelFlag;
use crate::zero_hour::format::map::map_script_list::MapScriptList;
use crate::zero_hour::format::map::map_script_list::map_script::{MapScript, MapScriptCall};
use crate::zero_hour::format::map::map_script_list::script_param::{ParamType, ScriptParam};
use crate::zero_hour::format::map::map_side::MapSide;
use crate::zero_hour::format::map::mood::Mood;
use crate::zero_hour::format::map::team_template::TeamTemplate;
use crate::zero_hour::looks::axes;
use crate::zero_hour::map::flag_modifier::FlagModifier;
use crate::zero_hour::map::map_players::MapPlayers;
use crate::zero_hour::map::map_scripts::scene_stage::{CameraEntry, SceneCall, SceneStage};
use crate::zero_hour::map::map_scripts::script_cues::ScriptCues;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::modifiers::mode_modifiers::{ModeModifiers, ModifierClash, ModifierSource};
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::stages::production_import::script_button::ScriptButton;
use crate::zero_hour::stages::production_import::script_press::ScriptPress;
use crate::zero_hour::stages::skirmish_ai_file::AiValues;

pub(crate) mod scene_stage;
pub(crate) mod script_cues;

/// The scripts a match of a map runs, as its data file holds them, in the order a frame runs them,
/// their groups, how many counters and timers they name, how many flags, how many names they give
/// units, what they play and show, as `C`, `ScriptCues` as the import reads them, then `NamedCues`,
/// what the package made of them; the map's teams they name, by their first use; and how each of
/// the map's players regards each, by their places, as the original's `Relationship` numbers it,
/// none on a map of no players (campaign.md, A side's regard is its own); the lists of unit
/// types they fill (campaign.md, A list of types is filled as its scripts run); and where the
/// camera of a match of a person's starts, none where the map names no place for it; and what the
/// mode plays its sides no person plays by, none on a map of no players (campaign.md, A side builds
/// by its build list; campaign.md, A side builds and recruits its teams).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct MapScriptsFile<C> {
    pub(crate) scripts: Vec<ScriptEntry>,
    pub(crate) groups: Vec<GroupEntry>,
    pub(crate) counters: usize,
    pub(crate) flags: usize,
    pub(crate) names: usize,
    #[serde(flatten)]
    pub(crate) cues: C,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) teams: Vec<TeamEntry>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) regards: Vec<Vec<i64>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) lists: Vec<TypeListEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) camera: Option<CameraEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) ai: Option<AiEntry>,
}

impl<C> MapScriptsFile<C> {
    /// Whether a script shows the map's sky.
    pub(crate) fn shows_sky(&self) -> bool {
        let calls = |script: &ScriptEntry| {
            let mut calls = script.actions.iter().chain(&script.actions_false);
            calls.any(|call| call.kind == MapScripts::SKY)
        };
        self.scripts.iter().any(calls)
    }
}

/// A script: its name, its group's place among the file's groups, none outside a group, its
/// flags, whether it runs at each level of difficulty, easy, normal and hard, by the level's
/// place, as `executeScript` tests `getGlobalDifficulty`, the frames between two of its
/// evaluations, 0 for every frame, its conditions as a list of lists, any one of which holds when
/// all of its own hold, its actions, its actions when its conditions do not hold, and the place of
/// the team its conditions name whose every instance it runs for, as `ScriptEngine` picks a
/// script's condition team: one of several instances, else a singleton's; and whether it sleeps
/// while it does not hold.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct ScriptEntry {
    pub(crate) name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) group: Option<usize>,
    pub(crate) active: bool,
    pub(crate) one_shot: bool,
    pub(crate) subroutine: bool,
    pub(crate) levels: [bool; 3],
    pub(crate) delay_frames: i64,
    pub(crate) conditions: Vec<Vec<CallEntry>>,
    pub(crate) actions: Vec<CallEntry>,
    pub(crate) actions_false: Vec<CallEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) team: Option<i64>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) sleeps: bool,
}

impl ScriptEntry {
    /// Whether it may sleep while it does not hold: one that is no subroutine, keeps no
    /// condition team, waits no frames between its evaluations and does nothing when it does not
    /// hold, whose conditions read only the flags, the counters and the timers, so an evaluation
    /// that does not hold changes nothing and its conditions turn only as those do.
    fn may_sleep(&self) -> bool {
        let framed = !self.subroutine && self.team.is_none() && self.delay_frames == 0;
        let state = |condition: &CallEntry| {
            matches!(
                condition.kind.as_str(),
                MapScripts::FLAG | MapScripts::COUNTER | MapScripts::TIMER_EXPIRED
            )
        };
        framed && self.actions_false.is_empty() && self.conditions.iter().flatten().all(state)
    }
}

/// A group of scripts: its name, whether it is active and a subroutine, and the places of its
/// scripts, from `start` up to `end`, as the file holds a group's scripts together.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct GroupEntry {
    pub(crate) name: String,
    pub(crate) active: bool,
    pub(crate) subroutine: bool,
    pub(crate) start: usize,
    pub(crate) end: usize,
}

/// A list of unit types: each type a script may put in it, by its first place among every list's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct TypeListEntry {
    pub(crate) start: usize,
    pub(crate) types: Vec<DeclaredName>,
}

/// A condition or an action: its kind, the original's internal name in lower case, and, for a
/// kind the mode runs, its parameters in order; a kind it does not run keeps none, and holds
/// false or does nothing.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct CallEntry {
    pub(crate) kind: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) params: Vec<MapParam>,
}

/// A parameter as the mode reads it: a whole number, which the place of a counter, a flag, a sound,
/// a piece of music, a caption and a science and the number of a relation, a radar event
/// and a science's availability are too; a truth;
/// a decimal; a comparison's operator; a unit's name, a table `{ name = <place>, unit = <place> }`;
/// a player, by its place among the map's players, a table `{ player = <place> }`; a team, by its
/// place among the map's teams, a table `{ team = <place> }`; a waypoint, by its place among the
/// map's markers of `waypoint`, a table `{ waypoint = <place> }`; an area, by its place among the
/// map's markers of `area`, a table `{ area = <place> }`; a kind of `KindOf`, by its tag, a table
/// `{ tag = "<tag>" }`; a list of unit types, by its place among the file's lists, a table `{ list
/// = <place> }`, and a type in one, by its place among every list's, a table `{ member = <place>
/// }`; a change of the camera's, a table of `move_camera`'s; a point of the engine's ground, a
/// table `{ point = [<x>, <z>] }`, its height dropped; an angle, a decimal of degrees from `x`; a
/// border, by two opposite corners of its play area on the engine's ground, a table `{ corners =
/// [[<x>, <z>], [<x>, <z>]] }`; a path's label, a table `{ path = "<label>" }`; a unit type, a
/// table `{ unit_type = "<type>" }`; a button, by its place among the file's buttons, a table `{
/// button = <place> }`; a panel flag, by its modifier and the value it is held at, a table `{
/// modifier = "<modifier>", when = <truth> }`; a mood, by its stance, a table `{ stance =
/// "<stance>" }`; the team or the unit the script runs for, a table
/// `{ this = "team" }` or `{ this = "unit" }`; a name of nothing of the map, as the original names it, a table `{ lost =
/// "<name>" }`, which names no place; or the places of the script and the group a script's name
/// names, a table of `script` and `group`, each absent where none holds the name.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub(crate) enum MapParam {
    Int(i64),
    Bool(bool),
    Decimal(Num),
    Operator(&'static str),
    Unit(UnitPlace),
    Player(PlayerPlace),
    Team(TeamPlace),
    Waypoint(WaypointPlace),
    Area(AreaPlace),
    Tag(TagName),
    List(TypeListPlace),
    Member(MemberPlace),
    Point(PointParam),
    Border(BorderParam),
    Path(PathLabel),
    Type(TypeName),
    Button(ButtonPlace),
    Press(PressPlace),
    Flag(FlagModifier),
    Stance(StanceName),
    This(ThisParam),
    Lost(LostName),
    Script(ScriptPlaces),
    Camera(Box<CameraEntry>),
}

/// A unit's name: its place among the names the map's scripts give units, as the mode keeps the
/// unit a script made of each, and the place among the map's units of the one the map places of
/// it, none for a name of none (campaign.md, A name is its newest unit's).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct UnitPlace {
    pub(crate) name: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) unit: Option<i64>,
}

/// A team's place among the map's teams.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct TeamPlace {
    pub(crate) team: i64,
}

/// A waypoint's place among the map's markers of `waypoint`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct WaypointPlace {
    pub(crate) waypoint: i64,
}

/// An area's place among the map's markers of `area`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct AreaPlace {
    pub(crate) area: i64,
}

/// The tag of a kind of `KindOf`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct TagName {
    pub(crate) tag: DeclaredName,
}

/// The stance of a mood.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct StanceName {
    pub(crate) stance: DeclaredName,
}

/// A list's place among the file's lists of unit types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct TypeListPlace {
    pub(crate) list: i64,
}

/// A type's place among those of every list of the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct MemberPlace {
    pub(crate) member: i64,
}

/// A point on the engine's ground plane, its `x` and `z`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct PointParam {
    pub(crate) point: [Num; 2],
}

/// Two opposite corners of a border's play area on the engine's ground plane, each its `x` and `z`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct BorderParam {
    pub(crate) corners: [[Num; 2]; 2],
}

/// A button's place among the file's buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct ButtonPlace {
    pub(crate) button: i64,
}

/// A press's place among the file's presses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct PressPlace {
    pub(crate) press: i64,
}

/// The label of a path of waypoints, in lower case, as their markers' `labels` hold it
/// (09-zero-hour.md, A path's label is lower case).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct PathLabel {
    pub(crate) path: String,
}

/// The unit type the package made of an object's template.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct TypeName {
    pub(crate) unit_type: DeclaredName,
}

/// A team prototype of the map's, as `TeamFactory::initFromSides` makes one: its name, the team
/// of the mode its units spawn on, the place of the player that owns it among the map's players,
/// none for the neutral side's, the places among the map's units of those placed on it, whether
/// it is a singleton, whose one instance a name finds only while active, whether an instance of it
/// stays once empty, as a player's own team does, the places of the subroutine each new instance
/// of it runs as the frame it is set active in ends, its unit types, what a reinforcement of it
/// brings, how its player's side builds and recruits it, and the stance of the mood of each unit
/// that joins it, none for a normal one (campaign.md, A team is its prototype's newest instance;
/// campaign.md, A player's own team is its units of no other; campaign.md, A side builds and
/// recruits its teams; campaign.md, A unit's mood is a stance).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct TeamEntry {
    pub(crate) name: String,
    pub(crate) team: DeclaredName,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) player: Option<i64>,
    pub(crate) units: Vec<i64>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) singleton: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) kept: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) on_create: Option<ScriptPlaces>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) members: Vec<TeamMember>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) reinforcement: Option<TeamReinforcement>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) ai: Option<TeamAi>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) stance: Option<DeclaredName>,
}

/// What `CREATE_REINFORCEMENT_TEAM` makes of a team, as `doCreateReinforcements` reads its
/// template, the most of each of its unit types: the place among the map's waypoints of the one it
/// starts at, none to start at its destination, the unit type of its transport, none for none or
/// one that delivers its payload from the air, whether its units start inside its own transports,
/// and whether its transports leave the map once they let them out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct TeamReinforcement {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) origin: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) transport: Option<DeclaredName>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) starts_full: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) transports_exit: bool,
}

/// A unit type of a team, with the least of it a build requires and the most it holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct TeamMember {
    pub(crate) unit_type: DeclaredName,
    pub(crate) least: i64,
    pub(crate) most: i64,
}

/// How a side builds and recruits a team of its own, as `TeamTemplateInfo` gives `AIPlayer` and
/// `Team::tryToRecruit` its values: its production priority, which a recruit's team must pass,
/// and what a success adds to it and a failure takes from it; whether another team may recruit
/// its units; the place among the map's waypoints of its home, none for none; the frames its
/// build may take, none below 1; the place of the script whose conditions let its side build it,
/// none for none, as `findScriptByName` finds it, and whether its actions run for the team as it
/// is built and while its members idle; the most instances its side builds; and whether its side
/// reinforces it (campaign.md, A side builds and recruits its teams; campaign.md, A side builds
/// the team its conditions call for).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct TeamAi {
    pub(crate) priority: i64,
    #[serde(skip_serializing_if = "is_zero")]
    pub(crate) rise: i64,
    #[serde(skip_serializing_if = "is_zero")]
    pub(crate) fall: i64,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) recruitable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) home: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) idle_frames: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) condition: Option<i64>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) acts: bool,
    pub(crate) most_instances: i64,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) reinforces: bool,
}

/// Whether `value` is 0, which a field of a number left out holds.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's `skip_serializing_if` passes a reference"
)]
const fn is_zero(value: &i64) -> bool {
    *value == 0
}

/// What the mode plays a map's computer sides by: the values `AIData` gives `AIPlayer`, as a
/// skirmish's bot reads them, and the entries of the sides' build lists, by side, then in each
/// list's order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct AiEntry {
    pub(crate) values: AiValues,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) bases: Vec<BuildListEntry>,
}

/// An entry of a side's build list: the place of its side's player among the map's players, the
/// unit type of its building, the ground point and the angle in degrees it stands at, how many
/// times it builds it, none for no end, the place among the map's units of the building standing
/// at the start, and the unit type of the hole its building leaves, which holds the entry until it
/// rebuilds the building.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct BuildListEntry {
    pub(crate) player: i64,
    pub(crate) unit_type: DeclaredName,
    pub(crate) point: [Num; 2],
    pub(crate) angle: Num,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) builds: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) unit: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) hole: Option<DeclaredName>,
}

/// A player's place among the map's players.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct PlayerPlace {
    pub(crate) player: i64,
}

/// The team or the unit a script runs for, as the mode finds it (campaign.md, A script runs after a
/// script).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct ThisParam {
    pub(crate) this: RunsFor,
}

/// What a script runs for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum RunsFor {
    Team,
    Unit,
}

/// A name of no unit, player or sound of the package's, as the original names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct LostName {
    pub(crate) lost: String,
}

/// The places of the first script and the first group of a name, as `ScriptEngine::findScript`
/// and `findGroup` find them (09-zero-hour.md, A script is enabled by its places).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct ScriptPlaces {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) script: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) group: Option<i64>,
}

/// What the import made of a map's scripts: its data file, none for a map whose match runs no
/// script, the kinds it keeps that the mode does not run, the names of the original's objects its
/// scripts name that the map's import made no unit of, the templates its scripts create that the
/// package made no unit type of, the names of the scripts it drops for a call that names no kind,
/// the templates of the transports its teams' reinforcements name that deliver their payload from
/// the air, whose units come at their destination with none, and the places among the map's areas
/// of those its scripts ask who came into or left, for the mode to watch.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct MapScripts {
    pub(crate) file: Option<MapScriptsFile<ScriptCues>>,
    pub(crate) not_run: BTreeSet<String>,
    pub(crate) no_unit: BTreeSet<String>,
    pub(crate) no_type: BTreeSet<String>,
    pub(crate) unnamed: BTreeSet<String>,
    pub(crate) delivers: BTreeSet<String>,
    pub(crate) watched: BTreeSet<usize>,
}

/// A kind of condition or action the rules package's mode runs: its name, the original's in lower
/// case, and the types of its parameters, as its template gives them (`ScriptEngine::init`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RunKind {
    pub(crate) name: &'static str,
    params: &'static [ParamType],
}

/// What a map's scripts' parameters resolve by: the map's units, whose names a script calls a unit
/// by, the names the original's objects hold, units or not, the money of a supply box, how long a
/// fade of the music takes, how long a guard chases a foe, the strengths of a shake of the view, the map's teams, the names of its waypoints and of its areas, each in
/// the order of their markers, the play area of each of its borders, none of one of no size, the unit type the package made of each template the scripts create
/// or a team brings, by its name, none of one it made none of, the name of the unit type each
/// template they only name would take, whether the package makes it or not, those of them that
/// deliver their payload from the air, the template of each of the map's teams, the tags of the
/// rules package, what the scripts move the camera over, and what the mode plays the map's
/// computer sides by.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ScriptNames<'a> {
    pub(crate) units: &'a [PlacedUnitData],
    pub(crate) objects: &'a BTreeSet<String>,
    pub(crate) box_value: NonZeroU32,
    pub(crate) music_fade_ms: u32,
    pub(crate) guard_chase_ms: u32,
    pub(crate) shakes: IniShakes,
    pub(crate) teams: &'a [TeamEntry],
    pub(crate) templates: &'a [TeamTemplate],
    pub(crate) waypoints: &'a [String],
    pub(crate) areas: &'a [String],
    pub(crate) borders: &'a [Option<Bounds>],
    pub(crate) types: &'a BTreeMap<String, Option<DeclaredName>>,
    pub(crate) named_types: &'a BTreeMap<String, DeclaredName>,
    pub(crate) delivers: &'a BTreeSet<String>,
    pub(crate) rules: &'a RulesNames,
    pub(crate) stage: &'a SceneStage,
    pub(crate) ai: Option<&'a AiEntry>,
}

/// A name of a script, a group or a counter of one list: whether its list is the first
/// human's copy, whose names of scripts and counters its qualifier sets apart from the others'
/// (`Parameter::qualify`), and its name.
type ListName<'a> = (bool, &'a str);

/// A list of scripts a match runs: whether it is the first human's copy, and the place of the
/// player whose list it is, `<This Player>` of its scripts, none for a list of no player's.
#[derive(Debug, Clone, Copy)]
struct RunList<'a> {
    copy: bool,
    this: Option<usize>,
    list: &'a MapScriptList,
}

/// `ScriptNames` as the conversion reads them: each named unit's place by its name; each player's
/// place by its name, and the person's; each team by its name, and each waypoint's and each area's
/// place by its name, the first of a name; each list of types by its name, and each type it may
/// hold by its place among every list's; the map's borders; the first call that makes the reveal of
/// each name, as no map gives one name two (campaign.md, A reveal's name is resolved by the
/// import); the places of the first script and the first group of each name; each counter's, each
/// flag's, each team's, each unit's name's, each sound's, each piece of music's, each caption's,
/// each button's and each science's place, by its first use, as `allocateCounter` and
/// `allocateFlag` make one; and whether the list converting is the copy, and whose it is.
#[derive(Debug)]
struct Resolve<'a> {
    by_name: BTreeMap<&'a str, usize>,
    players: BTreeMap<&'a str, usize>,
    person: Option<usize>,
    objects: &'a BTreeSet<String>,
    box_value: NonZeroU32,
    music_fade_ms: u32,
    guard_chase_ms: u32,
    shakes: IniShakes,
    team_entries: BTreeMap<&'a str, &'a TeamEntry>,
    templates: BTreeMap<&'a str, &'a TeamTemplate>,
    teams: BTreeMap<&'a str, usize>,
    waypoints: BTreeMap<&'a str, usize>,
    areas: BTreeMap<&'a str, usize>,
    borders: &'a [Option<Bounds>],
    reveals: BTreeMap<&'a str, &'a MapScriptCall>,
    types: &'a BTreeMap<String, Option<DeclaredName>>,
    named_types: &'a BTreeMap<String, DeclaredName>,
    lists: BTreeMap<&'a str, usize>,
    members: BTreeMap<(&'a str, &'a str), usize>,
    delivers: &'a BTreeSet<String>,
    rules: &'a RulesNames,
    stage: &'a SceneStage,
    names: BTreeMap<&'a str, usize>,
    scripts: BTreeMap<ListName<'a>, usize>,
    groups: BTreeMap<ListName<'a>, usize>,
    counters: BTreeMap<ListName<'a>, usize>,
    flags: BTreeMap<ListName<'a>, usize>,
    sounds: BTreeMap<&'a str, usize>,
    music: BTreeMap<&'a str, usize>,
    captions: BTreeMap<&'a str, usize>,
    buttons: BTreeMap<ScriptButton, usize>,
    sciences: BTreeMap<&'a str, usize>,
    priority_sets: BTreeMap<&'a str, usize>,
    presses: BTreeMap<ScriptPress, usize>,
    copy: bool,
    this: Option<usize>,
}

impl MapScripts {
    /// The kinds of the conditions, then of the actions, that the rules package's mode runs,
    /// `packages/zero-hour/scripts/mode.rhai`, whose test finds each there.
    pub(crate) const RUN: [RunKind; 236] = {
        use ParamType::{
            AiMood, Angle, AttackPrioritySet, Boolean, Boundary, CommandButton,
            CommandButtonAbility, CommandButtonAllAbilities, Comparison, Counter, Dialog, Flag,
            Int, KindOfParam, LeftOrRight, Music, ObjectPanelFlag, ObjectStatus, ObjectType,
            ObjectTypeList, Point, RadarEventType, Real, Relation, RevealName, Science,
            ScienceAvailability, Script, ScriptSubroutine, ShakeIntensity, Side, Sound,
            SpecialPower, SurfacesAllowed, Team, TextString, TriggerArea, Unit, Waypoint,
            WaypointPath,
        };
        const OF_TEAM: &[ParamType] = &[Team, TriggerArea, SurfacesAllowed];
        const FADE: &[ParamType] = &[Real, Real, Int, Int, Int];
        const fn kind(name: &'static str, params: &'static [ParamType]) -> RunKind {
            RunKind { name, params }
        }
        [
            kind("condition_true", &[]),
            kind("named_destroyed", &[Unit]),
            kind("timer_expired", &[Counter]),
            kind("counter", &[Counter, Comparison, Int]),
            kind("player_all_destroyed", &[Side]),
            kind("flag", &[Flag, Boolean]),
            kind("named_not_destroyed", &[Unit]),
            kind("named_owned_by_player", &[Unit, Side]),
            kind("named_attacked_by_player", &[Unit, Side]),
            kind("team_attacked_by_player", &[Team, Side]),
            kind("named_attacked_by_objecttype", &[Unit, ObjectType]),
            kind("team_attacked_by_objecttype", &[Team, ObjectType]),
            kind("named_inside_area", &[Unit, TriggerArea]),
            kind("named_outside_area", &[Unit, TriggerArea]),
            kind("named_entered_area", &[Unit, TriggerArea]),
            kind("named_exited_area", &[Unit, TriggerArea]),
            kind("team_inside_area_partially", OF_TEAM),
            kind("team_inside_area_entirely", OF_TEAM),
            kind("team_outside_area_entirely", OF_TEAM),
            kind("team_entered_area_partially", OF_TEAM),
            kind("team_entered_area_entirely", OF_TEAM),
            kind("team_exited_area_partially", OF_TEAM),
            kind(
                "player_has_comparison_unit_type_in_trigger_area",
                &[Side, Comparison, Int, ObjectType, TriggerArea],
            ),
            kind(
                "player_has_comparison_unit_kind_in_trigger_area",
                &[Side, Comparison, Int, KindOfParam, TriggerArea],
            ),
            kind("skirmish_player_has_units_in_area", &[Side, TriggerArea]),
            kind("skirmish_player_is_outside_area", &[Side, TriggerArea]),
            kind("skirmish_player_has_been_attacked_by_player", &[Side, Side]),
            kind("team_destroyed", &[Team]),
            kind("team_has_units", &[Team]),
            kind(
                "skirmish_value_in_area",
                &[Side, Comparison, Int, TriggerArea],
            ),
            kind("named_discovered", &[Unit, Side]),
            kind("team_discovered", &[Team, Side]),
            kind("type_sighted", &[Unit, ObjectType, Side]),
            kind("enemy_sighted", &[Unit, Relation, Side]),
            kind("has_finished_speech", &[Dialog]),
            kind("has_finished_audio", &[Sound]),
            kind("music_track_has_completed", &[Music, Int]),
            kind("camera_movement_finished", &[]),
            kind("player_has_credits", &[Int, Comparison, Side]),
            kind(
                "player_has_object_comparison",
                &[Side, Comparison, Int, ObjectType],
            ),
            kind("unit_has_object_status", &[Unit, ObjectStatus]),
            kind("unit_health", &[Unit, Comparison, Int]),
            kind("named_has_free_container_slots", &[Unit]),
            kind("player_set_money", &[Side, Int]),
            kind("player_give_money", &[Side, Int]),
            kind("player_enable_base_construction", &[Side]),
            kind("player_disable_base_construction", &[Side]),
            kind("player_enable_unit_construction", &[Side]),
            kind("player_disable_unit_construction", &[Side]),
            kind("build_team", &[Team]),
            kind("recruit_team", &[Team, Real]),
            kind("team_available_for_recruitment", &[Team, Boolean]),
            kind("team_increase_priority", &[Team]),
            kind("team_decrease_priority", &[Team]),
            kind("set_base_construction_speed", &[Side, Int]),
            kind("player_set_ranklevellimit", &[Int]),
            kind("player_set_ranklevel", &[Side, Int]),
            kind("player_grant_science", &[Side, Science]),
            kind("player_affect_receiving_experience", &[Side, Real]),
            kind("radar_force_enable", &[]),
            kind("radar_revert_to_normal", &[]),
            kind("radar_disable", &[]),
            kind("radar_enable", &[]),
            kind("player_select_skillset", &[Side, Int]),
            kind("named_set_stealth_enabled", &[Unit, Boolean]),
            kind("team_set_unmanned_status", &[Team]),
            kind("team_transfer_to_player", &[Team, Side]),
            kind(
                "team_move_towards_nearest_object_type",
                &[Team, ObjectType, TriggerArea],
            ),
            kind("show_weather", &[Boolean]),
            kind("object_allow_bonuses", &[Boolean]),
            kind(Self::WRECK_TIME, &[Real]),
            kind("named_kill", &[Unit]),
            kind("named_damage", &[Unit, Int]),
            kind("named_delete", &[Unit]),
            kind(Self::WAREHOUSE, &[Unit, Int]),
            kind("set_timer", &[Counter, Int]),
            kind(Self::MSEC_TIMER, &[Counter, Real]),
            kind(Self::ADD_MSEC_TIMER, &[Real, Counter]),
            kind("set_random_timer", &[Counter, Int, Int]),
            kind(Self::RANDOM_MSEC_TIMER, &[Counter, Real, Real]),
            kind("stop_timer", &[Counter]),
            kind("restart_timer", &[Counter]),
            kind("set_counter", &[Counter, Int]),
            kind("increment_counter", &[Int, Counter]),
            kind("decrement_counter", &[Int, Counter]),
            kind("enable_script", &[Script]),
            kind("disable_script", &[Script]),
            kind("camera_fade_add", FADE),
            kind("camera_fade_subtract", FADE),
            kind("camera_fade_multiply", FADE),
            kind("camera_fade_saturate", FADE),
            kind("camera_follow_named", &[Unit, Boolean]),
            kind("camera_stop_follow", &[]),
            kind("camera_letterbox_begin", &[]),
            kind("camera_letterbox_end", &[]),
            kind(Self::GRAYS[0], &[Int]),
            kind(Self::GRAYS[1], &[Int]),
            kind(Self::SKY, &[]),
            kind("draw_skybox_end", &[]),
            kind("screen_shake", &[ShakeIntensity]),
            kind(Self::TREMOR, &[Waypoint, Real, Real, Real]),
            kind("named_flash", &[Unit, Int]),
            kind("team_flash", &[Team, Int]),
            kind("named_flash_white", &[Unit, Int]),
            kind("team_flash_white", &[Team, Int]),
            kind("disable_input", &[]),
            kind("enable_input", &[]),
            kind("options_set_drawicon_ui_mode", &[Boolean]),
            kind("freeze_time", &[]),
            kind("unfreeze_time", &[]),
            kind("play_sound_effect", &[Sound]),
            kind(Self::VOLUME, &[Sound, Real]),
            kind("audio_restore_volume_type", &[Sound]),
            kind("audio_restore_volume_all_type", &[]),
            kind("play_sound_effect_at", &[Sound, Waypoint]),
            kind(Self::SOUND_OF_UNIT, &[TextString, Unit]),
            kind("sound_disable_type", &[Sound]),
            kind("sound_enable_type", &[Sound]),
            kind("sound_enable_all", &[]),
            kind("sound_remove_type", &[Sound]),
            kind("sound_remove_all_disabled", &[]),
            kind(Self::CLASS_VOLUMES[0], &[Real]),
            kind(Self::CLASS_VOLUMES[1], &[Real]),
            kind(Self::CLASS_VOLUMES[2], &[Real]),
            kind("speech_play", &[Dialog, Boolean]),
            kind("eva_set_enabled_disabled", &[Boolean]),
            kind(Self::MUSIC, &[Music, Boolean, Boolean]),
            kind(Self::CAPTION, &[TextString, Int]),
            kind("map_reveal_at_waypoint", &[Waypoint, Real, Side]),
            kind("map_reveal_all", &[Side]),
            kind("map_shroud_at_waypoint", &[Waypoint, Real, Side]),
            kind("map_shroud_all", &[Side]),
            kind("disable_scoring", &[]),
            kind("enable_scoring", &[]),
            kind("player_exclude_from_score_screen", &[Side]),
            kind("map_reveal_all_perm", &[Side]),
            kind("map_reveal_all_undo_perm", &[Side]),
            kind(Self::REVEAL, &[Waypoint, Real, Side, RevealName]),
            kind(Self::UNDO_REVEAL, &[RevealName]),
            kind("map_switch_border", &[Boundary]),
            kind("enable_border_shroud", &[]),
            kind("disable_border_shroud", &[]),
            kind("radar_create_event", &[Point, RadarEventType]),
            kind("object_create_radar_event", &[Unit, RadarEventType]),
            kind("team_create_radar_event", &[Team, RadarEventType]),
            kind("victory", &[]),
            kind("defeat", &[]),
            kind("set_flag", &[Flag, Boolean]),
            kind("call_subroutine", &[ScriptSubroutine]),
            kind("no_op", &[]),
            kind("player_relates_player", &[Side, Side, Relation]),
            kind(
                "player_set_override_relation_to_team",
                &[Side, Team, Relation],
            ),
            kind("player_remove_override_relation_to_team", &[Side, Team]),
            kind(
                "team_set_override_relation_to_player",
                &[Team, Side, Relation],
            ),
            kind(
                "team_set_override_relation_to_team",
                &[Team, Team, Relation],
            ),
            kind(
                "create_named_on_team_at_waypoint",
                &[Unit, ObjectType, Team, Waypoint],
            ),
            kind(
                "create_unnamed_on_team_at_waypoint",
                &[ObjectType, Team, Waypoint],
            ),
            kind(
                "unit_spawn_named_location_orientation",
                &[Unit, ObjectType, Team, Point, Angle],
            ),
            kind(Self::CREATE, &[ObjectType, Team, Point, Angle]),
            kind("create_reinforcement_team", &[Team, Waypoint]),
            kind("team_delete", &[Team]),
            kind("team_merge_into_team", &[Team, Team]),
            kind("move_team_to", &[Team, Waypoint]),
            kind("move_named_unit_to", &[Unit, Waypoint]),
            kind("team_follow_waypoints", &[Team, WaypointPath, Boolean]),
            kind(
                "team_follow_waypoints_exact",
                &[Team, WaypointPath, Boolean],
            ),
            kind("named_follow_waypoints", &[Unit, WaypointPath]),
            kind("named_follow_waypoints_exact", &[Unit, WaypointPath]),
            kind("team_stop", &[Team]),
            kind("named_stop", &[Unit]),
            kind("named_set_held", &[Unit, Boolean]),
            kind("named_set_attitude", &[Unit, AiMood]),
            kind("team_set_attitude", &[Team, AiMood]),
            kind("set_train_held", &[Unit, Boolean]),
            kind("named_set_evac_left_or_right", &[Unit, LeftOrRight]),
            kind(
                "unit_affect_object_panel_flags",
                &[Unit, ObjectPanelFlag, Boolean],
            ),
            kind(
                "team_affect_object_panel_flags",
                &[Team, ObjectPanelFlag, Boolean],
            ),
            kind("team_hunt", &[Team]),
            kind("named_hunt", &[Unit]),
            kind("team_stop_and_disband", &[Team]),
            kind("idle_all_units", &[]),
            kind("team_guard", &[Team]),
            kind("named_guard", &[Unit]),
            kind("team_guard_position", &[Team, Waypoint]),
            kind("team_guard_object", &[Team, Unit]),
            kind("team_attack_team", &[Team, Team]),
            kind("team_attack_named", &[Team, Unit]),
            kind("named_attack_named", &[Unit, Unit]),
            kind("named_attack_team", &[Unit, Team]),
            kind("team_enter_named", &[Team, Unit]),
            kind("named_enter_named", &[Unit, Unit]),
            kind("team_garrison_specific_building", &[Team, Unit]),
            kind("named_garrison_specific_building", &[Unit, Unit]),
            kind("named_exit_all", &[Unit]),
            kind("team_exit_all", &[Team]),
            kind("exit_specific_building", &[Unit]),
            kind("named_exit_building", &[Unit]),
            kind("team_exit_all_buildings", &[Team]),
            kind("team_garrison_nearest_building", &[Team]),
            kind("named_garrison_nearest_building", &[Unit]),
            kind("team_panic", &[Team, WaypointPath]),
            kind("team_guard_area", &[Team, TriggerArea]),
            kind("team_attack_area", &[Team, TriggerArea]),
            kind("named_attack_area", &[Unit, TriggerArea]),
            kind(
                "set_attack_priority_thing",
                &[AttackPrioritySet, ObjectType, Int],
            ),
            kind(
                "set_attack_priority_kind_of",
                &[AttackPrioritySet, KindOfParam, Int],
            ),
            kind("set_default_attack_priority", &[AttackPrioritySet, Int]),
            kind("team_apply_attack_priority_set", &[Team, AttackPrioritySet]),
            kind(
                "named_apply_attack_priority_set",
                &[Unit, AttackPrioritySet],
            ),
            kind(Self::LISTS[0], &[ObjectTypeList, ObjectType]),
            kind(Self::LISTS[1], &[ObjectTypeList, ObjectType]),
            kind(Self::BUTTONS[0], &[CommandButton, ObjectType]),
            kind(Self::BUTTONS[1], &[CommandButton, ObjectType, Int]),
            kind(
                "player_science_availability",
                &[Side, Science, ScienceAvailability],
            ),
            kind(
                "named_use_commandbutton_ability",
                &[Unit, CommandButtonAbility],
            ),
            kind(
                "named_use_commandbutton_ability_on_named",
                &[Unit, CommandButtonAbility, Unit],
            ),
            kind(
                "named_use_commandbutton_ability_at_waypoint",
                &[Unit, CommandButtonAbility, Waypoint],
            ),
            kind(
                "team_use_commandbutton_ability",
                &[Team, CommandButtonAllAbilities],
            ),
            kind(
                "team_use_commandbutton_ability_on_named",
                &[Team, CommandButtonAllAbilities, Unit],
            ),
            kind(
                "team_use_commandbutton_ability_at_waypoint",
                &[Team, CommandButtonAllAbilities, Waypoint],
            ),
            kind(
                "named_fire_special_power_at_waypoint",
                &[Unit, SpecialPower, Waypoint],
            ),
            kind(
                "named_fire_special_power_at_named",
                &[Unit, SpecialPower, Unit],
            ),
            kind(
                "named_set_special_power_countdown",
                &[Unit, SpecialPower, Int],
            ),
            kind("named_stop_special_power_countdown", &[Unit, SpecialPower]),
            kind("named_start_special_power_countdown", &[Unit, SpecialPower]),
            kind("team_execute_sequential_script", &[Team, Script]),
            kind(
                "team_execute_sequential_script_looping",
                &[Team, Script, Int],
            ),
            kind("team_stop_sequential_script", &[Team]),
            kind("unit_execute_sequential_script", &[Unit, Script]),
            kind("unit_stop_sequential_script", &[Unit]),
            kind("team_guard_for_framecount", &[Team, Int]),
            kind("team_wait_for_not_contained_all", &[Team]),
            kind("team_load_transports", &[Team]),
            kind(Self::TUNNELS, &[Team]),
            kind("team_wander", &[Team, WaypointPath]),
            kind("team_wander_in_place", &[Team]),
        ]
    };

    /// The kinds that make a unit of the type they name, whose types the package makes; every other
    /// kind only names one.
    const MAKES: [&str; 4] = [
        "create_named_on_team_at_waypoint",
        "create_unnamed_on_team_at_waypoint",
        "unit_spawn_named_location_orientation",
        Self::CREATE,
    ];

    /// The action that makes an unnamed unit at a point, facing an angle.
    const CREATE: &str = "create_object";

    /// The actions that put a type in a list and take it from it.
    const LISTS: [&str; 2] = ["objectlist_addobjecttype", "objectlist_removeobjecttype"];

    /// The actions that take a button from a type's panel and add one to it, of one parameter, the
    /// place of the button among the file's.
    const BUTTONS: [&str; 2] = [
        "commandbar_remove_button_objecttype",
        "commandbar_add_button_objecttype_slot",
    ];

    /// The places of a command set, `MAX_COMMANDS_PER_SET`.
    const SET_PLACES: RangeInclusive<u8> = 1..=18;

    /// The conditions that ask who came into or left an area, or whether a team stands in it,
    /// which the mode then watches (09-zero-hour.md, An area's units are the engine's to find).
    const WATCHES: [&str; 7] = [
        "named_entered_area",
        "named_exited_area",
        "team_entered_area_partially",
        "team_entered_area_entirely",
        "team_exited_area_partially",
        "team_inside_area_partially",
        "team_outside_area_entirely",
    ];

    /// The areas a skirmish's scripts name by the player whose they are, each with the area of the
    /// player of the first start, the one place a map's own player has
    /// (`getQualifiedTriggerAreaByName`, `Player::getMpStartIndex`).
    const PERIMETERS: [(&str, &str); 2] = [
        ("[Skirmish]MyInnerPerimeter", "InnerPerimeter1"),
        ("[Skirmish]MyOuterPerimeter", "OuterPerimeter1"),
    ];

    /// The action that has a team guard its player's tunnels, whose one added parameter is how many
    /// frames each of its units chases a foe.
    const TUNNELS: &str = "team_guard_in_tunnel_network";

    /// The names of the team and of the unit a script runs for (`THIS_TEAM`, `THIS_OBJECT`).
    const THIS_TEAM: &str = "<This Team>";
    const THIS_UNIT: &str = "<This Object>";

    /// The action that sets a supply dock's value.
    const WAREHOUSE: &str = "warehouse_set_value";

    /// The action that sets a timer of seconds.
    const MSEC_TIMER: &str = "set_millisecond_timer";

    /// The action that adds seconds to a timer.
    const ADD_MSEC_TIMER: &str = "add_to_msec_timer";

    /// The action that sets a timer of a random whole number of seconds.
    const RANDOM_MSEC_TIMER: &str = "set_random_msec_timer";

    /// The action that sets a sound's volume.
    const VOLUME: &str = "audio_override_volume_type";

    /// The actions that set the volume of the sounds, the speech and the music.
    const CLASS_VOLUMES: [&str; 3] = ["sound_set_volume", "speech_set_volume", "music_set_volume"];

    /// The action that plays a sound, named by its text, at a unit.
    const SOUND_OF_UNIT: &str = "sound_play_named";

    /// The action that sets the music.
    const MUSIC: &str = "music_set_track";

    /// The action that shows a caption.
    const CAPTION: &str = "show_military_caption";

    /// The most sets of target priorities the scripts name, as the script engine's
    /// `MAX_ATTACK_PRIORITIES` holds after its default, the first (`ScriptEngine::findAttackInfo`);
    /// one past them is -1, whose calls the mode skips, as the engine makes none past them
    /// (04-capabilities/control.md, A unit may rank its targets by a set of priorities).
    const PRIORITY_SETS: usize = 255;

    /// The action the mode runs for each of the camera's moves but a turn toward a unit, of one
    /// parameter, the change it makes (campaign.md, A scene's camera is converted to meters and
    /// degrees).
    pub(crate) const CAMERA: &str = "camera";

    /// The action that sets how long the wrecks thrown from then on stay.
    const WRECK_TIME: &str = "scripting_override_hulk_lifetime";

    /// The status of an object a script asks for that a tag says, its set's of a car bomb
    /// (`Object::setCarBomb`).
    const CAR_BOMB: &str = "IS_CARBOMB";

    /// The prefix of the actions that set the fade.
    const FADE: &str = "camera_fade_";

    /// The actions that turn the world gray and back, over frames.
    const GRAYS: [&str; 2] = ["camera_bw_mode_begin", "camera_bw_mode_end"];

    /// The action that shows the map's sky.
    const SKY: &str = "draw_skybox_begin";

    /// The conditions that read a flag, a counter and a timer.
    const FLAG: &str = "flag";
    const COUNTER: &str = "counter";
    const TIMER_EXPIRED: &str = "timer_expired";

    /// The action that turns the view to and fro by a place.
    const TREMOR: &str = "camera_add_shaker_at";

    /// The action that reveals a place until the action that names it undoes it, and that one.
    const REVEAL: &str = "map_reveal_permanently_at_waypoint";
    const UNDO_REVEAL: &str = "map_undo_reveal_permanently_at_waypoint";

    /// The prefix of the actions that reveal and shroud the map for a side, each of the person's
    /// where no player is of the side's name (`doRevealMapEntire`).
    const SHROUDS: &str = "map_";

    /// The actions that set how the original's engine draws, which change nothing a match here
    /// draws, so no script keeps them (campaign.md, An engine's tuning is dropped).
    const TUNES: [&str; 5] = [
        "set_fps_limit",
        "options_set_particle_cap_mode",
        "options_set_occlusion_mode",
        "resize_view_guardband",
        "oversize_terrain",
    ];

    /// The mode's timer that runs the map's scripts each tick.
    pub(crate) const TIMER: &str = "map_scripts";

    /// The fields of the mode's state that hold what the map's scripts change, none sent to a
    /// client: the frames run, and, by place, whether each script and each group is active, the
    /// frame each script is next evaluated at, the scripts asleep, each counter's value and
    /// whether it counts down, a timer, each flag's value, and how each player regards each, a row
    /// of the players' count a player; each team a script's relation override names, in the order
    /// they came, and each override, the pair of those it relates and how the first regards the
    /// second; the units the scripts keep, on a team or of a name: the id of each, each instance's
    /// first among them, each team's first instance, newest first, each instance's state, each team's player, -1 for the
    /// neutral side, and whether one was set created, and the unit each name holds, -1 for none, as
    /// a unit gone leaves the list of units alone;
    /// whether each type of the lists is in its own; the frame each sound a condition asked the end
    /// of ends at, by its place, 0 for none asked; and the place after the music's the scripts set,
    /// 0 for none, and the frame it was set at; and the frame each of the camera's changes of place
    /// or facing, of height and of tilt ends at, and whether a script froze time; and each script
    /// that runs after a script for a team or a unit, and each unit that guards its player's
    /// tunnels, as `map_sequences` and `map_tunnelers` read them; and of each entry of the sides'
    /// build lists its building, its builds left, the frame its building fell at, the frame it was
    /// ordered at and its builder, and whether each player may not build its base; and whether
    /// each player may build its units, the frames of its side's delays, of its orders' next fill
    /// and of its team timer, each a frame while it may build its units and the frames left while
    /// not, as `map_ai_paused` keeps them, and its seconds between teams, the frame its sides'
    /// pass is next due at, the teams they build and recruit, as `map_queue_read` reads them, each
    /// unit a train made with its factory, by their ids, for the next frame to hand out, and of
    /// each team its production priority and the frame its conditions next let it be built at,
    /// and of each player the skill set it buys from and its points as it last bought
    /// (09-zero-hour.md, The scripts' memory is the mode's state; 09-zero-hour.md, A script of the
    /// scripts' state sleeps until that state turns; campaign.md, A team is its prototype's newest
    /// instance; campaign.md, A side builds by its build list; campaign.md, A
    /// side builds and recruits its teams; campaign.md, A side builds the team its conditions call
    /// for).
    pub(crate) fn state() -> BTreeMap<DeclaredName, StateFieldDecl> {
        let field = |kind| StateFieldDecl {
            decl: StateDecl::new(kind, None).expect("a type's zero is its default"),
            audience: Audience::None,
        };
        [
            ("map_frame", StateType::Int),
            ("map_active", StateType::BoolList),
            ("map_next", StateType::IntList),
            ("map_sleeping", StateType::IntList),
            ("map_groups", StateType::BoolList),
            ("map_counters", StateType::IntList),
            ("map_timers", StateType::BoolList),
            ("map_flags", StateType::BoolList),
            ("map_regards", StateType::IntList),
            ("map_teams_apart", StateType::IntList),
            ("map_override_pairs", StateType::IntList),
            ("map_override_regards", StateType::IntList),
            ("map_unit_ids", StateType::IntList),
            ("map_team_starts", StateType::IntList),
            ("map_team_slots", StateType::IntList),
            ("map_team_states", StateType::IntList),
            ("map_team_players", StateType::IntList),
            ("map_teams_created", StateType::Bool),
            ("map_deliveries", StateType::IntList),
            ("map_name_holders", StateType::IntList),
            ("map_listed", StateType::BoolList),
            ("map_sound_ends", StateType::IntList),
            ("map_music", StateType::Int),
            ("map_music_from", StateType::Int),
            ("map_camera_ends", StateType::IntList),
            ("map_frozen", StateType::Bool),
            ("map_runs", StateType::IntList),
            ("map_tunnel_guards", StateType::IntList),
            ("map_bases", StateType::IntList),
            ("map_bases_off", StateType::BoolList),
            ("map_base_next", StateType::IntList),
            ("map_base_ready", StateType::IntList),
            ("map_units_on", StateType::BoolList),
            ("map_ai_next", StateType::IntList),
            ("map_ai_timer", StateType::IntList),
            ("map_ai_seconds", StateType::IntList),
            ("map_ai_due", StateType::Int),
            ("map_ai_queue", StateType::IntList),
            ("map_ai_trained", StateType::IntList),
            ("map_ai_priority", StateType::IntList),
            ("map_ai_checks", StateType::IntList),
            ("map_ai_skillsets", StateType::IntList),
            ("map_ai_points", StateType::IntList),
            ("map_priority_sets", StateType::IntList),
            ("map_priority_named", StateType::BoolList),
        ]
        .into_iter()
        .map(|(name, kind)| {
            (
                DeclaredName::new(name).expect("a field's name"),
                field(kind),
            )
        })
        .collect()
    }

    /// The modifier a script's hold gives a unit, and the tag it grants, which blocks its moves.
    const HELD: &str = "held";

    /// The modifier a script that freezes time gives every unit, and the tag it grants, which blocks
    /// all it does.
    const FROZEN: &str = "frozen";

    /// The modifier of a unit whose special power's countdown a script stopped, and the tag it
    /// grants, which blocks its casts.
    const POWER_PAUSED: &str = "power_paused";

    /// The modifiers, each of its own tag, of a unit a script flashes, in its player's color and in
    /// white (campaign.md, A flash is a modifier).
    pub(crate) const FLASHES: [&str; 2] = ["flash", "flash_white"];

    /// Gives the mode the modifiers of a script's hold, of a frozen time, of a power's stopped
    /// countdown, of a unit's flashes, of a held train and of a car's side (campaign.md, A hold is a
    /// modifier; campaign.md, A frozen time holds every unit; campaign.md, A stopped countdown is a
    /// modifier; campaign.md, A flash is a modifier; campaign.md, A held train is a modifier;
    /// campaign.md, A car's side is a modifier).
    pub(crate) fn declare(
        modifiers: &mut ModeModifiers,
        names: &RulesNames,
    ) -> Result<(), ModifierClash> {
        let holds = [Self::HELD, Self::FROZEN, Self::POWER_PAUSED];
        let held = holds
            .into_iter()
            .chain(Self::FLASHES)
            .map(|name| DeclaredName::new(name).expect("a script's modifier is a declared name"));
        let trains = [&names.train_held].into_iter().chain(&names.evacuates);
        for name in held.chain(trains.cloned()) {
            let modifier = ImportedModifier::tagged(&name);
            modifiers.insert(ModifierSource::MapScript, name, modifier)?;
        }
        Ok(())
    }

    /// The frames of a second (`LOGICFRAMES_PER_SECOND`), as a script's delay counts them.
    const FRAMES_PER_SECOND: i64 = 30;

    /// The frames of a millisecond, `LOGICFRAMES_PER_MSEC_REAL`, as the game's `f32` holds it.
    const FRAMES_PER_MS: f32 = 30.0 / 1000.0;

    /// The most seconds a random timer of seconds draws from, whose frames fit the `i32` a timer
    /// counts in: `i32::MAX / 30`.
    const RANDOM_SECONDS_MAX: i64 = 71_582_788;

    /// Turns each of `params`, a count of frames of 0 or more, into milliseconds; none for another.
    fn frames_to_ms(params: &mut [MapParam]) -> Option<()> {
        for param in params {
            let MapParam::Int(frames @ 0..) = param else {
                return None;
            };
            *frames = *frames * 1000 / Self::FRAMES_PER_SECOND;
        }
        Some(())
    }

    /// The scripts a multiplayer match of the map of `sides` runs, as `prepareForMP_or_Skirmish`
    /// and `Player::initFromDict` leave them: the lists of the sides of the civilian faction,
    /// each once, in the sides' order, then the first of them again, as the first human player
    /// takes a copy of it, whose names of scripts, teams, counters and flags its qualifier sets
    /// apart; every other side's list is dropped with its side, but for the last side left, which
    /// the game keeps. A unit's name resolves by `names`, and no side's to a player; an error for
    /// a parameter the mode reads of a type it does not, or of a value its kind does not take.
    pub(crate) fn of_skirmish(sides: &[MapSide], names: ScriptNames<'_>) -> Result<Self, MapError> {
        let mut kept: Vec<&MapSide> = sides.iter().collect();
        let mut at = 0;
        while at < kept.len() {
            if kept[at].faction == Self::CIVILIAN {
                at += 1;
            } else if kept.len() == 1 {
                break;
            } else {
                kept.remove(at);
            }
        }
        let copied = sides.iter().find(|side| side.faction == Self::CIVILIAN);
        let lists: Vec<RunList<'_>> = (kept.iter().map(|side| (false, *side)))
            .chain(copied.map(|side| (true, side)))
            .map(|(copy, side)| RunList {
                copy,
                this: None,
                list: &side.scripts,
            })
            .collect();
        Self::convert(&lists, &[], names)
    }

    /// The scripts a match of the map of `sides` and its `players` runs, as `ScriptEngine::update`
    /// runs every side's list in the sides' order, none copied, each as its side's player's,
    /// `<This Player>` of its scripts, and the neutral side's of none (campaign.md, Every side's
    /// list runs), and how each player's side regards each other's, as `PlayerList::newGame` sets
    /// it, and itself as an ally. A unit's name resolves by `names`, and a side's to its player,
    /// `<Local Player>` to the person's; an error as `of_skirmish` gives one.
    pub(crate) fn of_sides(
        sides: &[MapSide],
        players: &[MapPlayerData],
        names: ScriptNames<'_>,
    ) -> Result<Self, MapError> {
        let lists: Vec<RunList<'_>> = (sides.iter())
            .map(|side| RunList {
                copy: false,
                this: players.iter().position(|player| player.name == side.name),
                list: &side.scripts,
            })
            .collect();
        let mut converted = Self::convert(&lists, players, names)?;
        if let Some(file) = &mut converted.file {
            let person = players
                .iter()
                .any(|player| player.plays == MapPlays::Person);
            file.camera = (names.stage.start().filter(|_| person)).map(|at| CameraEntry {
                at: Some(at),
                ..CameraEntry::default()
            });
            let side = |player: &MapPlayerData| {
                let named = sides.iter().find(|side| side.name == player.name);
                named.expect("a map's player is of its side")
            };
            file.regards = (players.iter())
                .map(|player| {
                    (players.iter())
                        .map(|other| {
                            let relation = if player.name == other.name {
                                Relation::Friendly
                            } else {
                                MapPlayers::regard(side(player), side(other))
                            };
                            Self::relation_number(relation)
                        })
                        .collect()
                })
                .collect();
        }
        Ok(converted)
    }

    /// The names of the templates the calls of `sides`' scripts name, of the kinds the mode runs:
    /// those they `make` units of, for the package to make a unit type of each, else the others.
    pub(crate) fn object_types(sides: &[MapSide], make: bool) -> BTreeSet<&str> {
        let calls = sides.iter().flat_map(|side| side.scripts.calls());
        let runs = |call: &&MapScriptCall| {
            let kind = call.kind.to_ascii_lowercase();
            Self::RUN.iter().any(|run| run.name == kind)
                && Self::MAKES.contains(&kind.as_str()) == make
        };
        let params = calls.filter(runs).flat_map(|call| &call.params);
        params
            .filter_map(|param| match param {
                ScriptParam::Value {
                    kind: ParamType::ObjectType,
                    text,
                    ..
                } => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    /// `relation`'s number, as the original's `Relationship` numbers `ENEMIES`, `NEUTRAL` and
    /// `ALLIES`.
    const fn relation_number(relation: Relation) -> i64 {
        match relation {
            Relation::Hostile => 0,
            Relation::Neutral => 1,
            Relation::Friendly => 2,
        }
    }

    /// The scripts of `lists`, in their order, of a map of `players`.
    fn convert(
        lists: &[RunList<'_>],
        players: &[MapPlayerData],
        names: ScriptNames<'_>,
    ) -> Result<Self, MapError> {
        let mut resolve = Resolve {
            by_name: (names.units.iter().enumerate())
                .filter_map(|(at, unit)| Some((unit.name.as_deref()?, at)))
                .collect(),
            players: (players.iter().enumerate())
                .map(|(at, player)| (player.name.as_str(), at))
                .collect(),
            person: (players.iter()).position(|player| player.plays == MapPlays::Person),
            objects: names.objects,
            box_value: names.box_value,
            music_fade_ms: names.music_fade_ms,
            guard_chase_ms: names.guard_chase_ms,
            shakes: names.shakes,
            team_entries: BTreeMap::new(),
            templates: (names.templates.iter())
                .map(|template| (template.name.as_str(), template))
                .collect(),
            teams: BTreeMap::new(),
            waypoints: BTreeMap::new(),
            areas: BTreeMap::new(),
            borders: names.borders,
            reveals: BTreeMap::new(),
            types: names.types,
            named_types: names.named_types,
            lists: BTreeMap::new(),
            members: BTreeMap::new(),
            delivers: names.delivers,
            rules: names.rules,
            stage: names.stage,
            names: BTreeMap::new(),
            scripts: BTreeMap::new(),
            groups: BTreeMap::new(),
            counters: BTreeMap::new(),
            flags: BTreeMap::new(),
            sounds: BTreeMap::new(),
            music: BTreeMap::new(),
            captions: BTreeMap::new(),
            buttons: BTreeMap::new(),
            sciences: BTreeMap::new(),
            priority_sets: BTreeMap::new(),
            presses: BTreeMap::new(),
            copy: false,
            this: None,
        };
        for team in names.teams {
            resolve.team_entries.entry(&team.name).or_insert(team);
        }
        for (at, waypoint) in names.waypoints.iter().enumerate() {
            resolve.waypoints.entry(waypoint).or_insert(at);
        }
        for (at, area) in names.areas.iter().enumerate() {
            resolve.areas.entry(area).or_insert(at);
        }
        let type_lists = resolve.lists(lists);
        resolve.place(lists);
        resolve.name_reveals(lists);
        let mut converted = Self::default();
        let mut file = MapScriptsFile {
            scripts: Vec::new(),
            groups: Vec::new(),
            counters: 0,
            flags: 0,
            names: 0,
            cues: ScriptCues::default(),
            teams: Vec::new(),
            regards: Vec::new(),
            lists: type_lists,
            camera: None,
            ai: names.ai.cloned(),
        };
        for run in lists {
            resolve.copy = run.copy;
            resolve.this = run.this;
            converted.list(run.list, &mut resolve, &mut file)?;
        }
        file.counters = resolve.counters.len();
        file.flags = resolve.flags.len();
        file.names = resolve.names.len();
        let mut teams = vec![None; resolve.teams.len()];
        for (name, place) in &resolve.teams {
            teams[*place] = Some(converted.team(resolve.team_entries[name], &resolve));
        }
        let own: BTreeSet<i64> = (teams.iter().flatten())
            .filter(|team| team.kept)
            .filter_map(|team| team.player)
            .collect();
        // The placed units of an own team are its player's of no other team, so each other team of
        // a player whose own the scripts name is written too (campaign.md, A player's own team is
        // its units of no other).
        let placed = names.teams.iter().filter(|team| {
            let named = resolve.teams.contains_key(team.name.as_str());
            !named && !team.units.is_empty() && team.player.is_some_and(|at| own.contains(&at))
        });
        file.teams = (teams.into_iter().flatten())
            .chain(placed.cloned())
            .collect();
        file.cues = ScriptCues {
            sounds: Self::placed(resolve.sounds),
            music: Self::placed(resolve.music),
            captions: Self::placed(resolve.captions),
            buttons: Self::placed(resolve.buttons),
            sciences: Self::placed(resolve.sciences),
            presses: Self::placed(resolve.presses),
        };
        if !file.scripts.is_empty() {
            converted.file = Some(file);
        }
        Ok(converted)
    }

    /// The names of `places`, each at its place.
    fn placed<N: Into<T>, T>(places: BTreeMap<N, usize>) -> Vec<T> {
        let mut names: Vec<(usize, N)> = (places.into_iter())
            .map(|(name, place)| (place, name))
            .collect();
        names.sort_unstable_by_key(|&(place, _)| place);
        names.into_iter().map(|(_, name)| name.into()).collect()
    }

    /// The faction of the sides whose scripts a multiplayer match keeps.
    const CIVILIAN: &str = "FactionCivilian";

    /// Adds the scripts of `list` to `file`: those outside a group, then each group's; a script
    /// of a call that names no kind is dropped, written down, as the mode cannot tell what it does.
    fn list<'a>(
        &mut self,
        list: &'a MapScriptList,
        resolve: &mut Resolve<'a>,
        file: &mut MapScriptsFile<ScriptCues>,
    ) -> Result<(), MapError> {
        for script in &list.scripts {
            if self.named(script) {
                let entry = self.script(script, None, resolve)?;
                file.scripts.push(entry);
            }
        }
        for group in &list.groups {
            let place = file.groups.len();
            let start = file.scripts.len();
            for script in &group.scripts {
                if self.named(script) {
                    let entry = self.script(script, Some(place), resolve)?;
                    file.scripts.push(entry);
                }
            }
            file.groups.push(GroupEntry {
                name: group.name.clone(),
                active: group.active,
                subroutine: group.subroutine,
                start,
                end: file.scripts.len(),
            });
        }
        Ok(())
    }

    /// Whether each call of `script` names its kind; else its name is written down.
    fn named(&mut self, script: &MapScript) -> bool {
        if script.unnamed.is_some() {
            self.unnamed.insert(script.name.clone());
        }
        script.unnamed.is_none()
    }

    /// The entry of `script`, of the group of place `group`.
    fn script<'a>(
        &mut self,
        script: &'a MapScript,
        group: Option<usize>,
        resolve: &mut Resolve<'a>,
    ) -> Result<ScriptEntry, MapError> {
        let mut calls = |calls: &'a [MapScriptCall]| {
            calls
                .iter()
                .map(|call| self.call(call, &script.name, resolve))
                .collect::<Result<Vec<_>, _>>()
        };
        let conditions = (script.conditions.iter())
            .map(|all| calls(all))
            .collect::<Result<_, _>>()?;
        let actions = self.actions(&script.actions, &script.name, resolve)?;
        let actions_false = self.actions(&script.actions_false, &script.name, resolve)?;
        let mut entry = ScriptEntry {
            name: script.name.clone(),
            group,
            active: script.active,
            one_shot: script.one_shot,
            subroutine: script.subroutine,
            levels: [script.easy, script.normal, script.hard],
            delay_frames: i64::from(script.delay_s) * Self::FRAMES_PER_SECOND,
            conditions,
            actions,
            actions_false,
            team: Self::condition_team(script, resolve),
            sleeps: false,
        };
        entry.sleeps = entry.may_sleep();
        Ok(entry)
    }

    /// The entries of `calls`, an action list of the script `script`: each as `call` gives it, but
    /// the camera's moves, each as the change it makes, and those that change the move before them
    /// left out, as it holds them, or written down as a kind the mode does not run where no move is
    /// before them.
    fn actions<'a>(
        &mut self,
        calls: &'a [MapScriptCall],
        script: &str,
        resolve: &mut Resolve<'a>,
    ) -> Result<Vec<CallEntry>, MapError> {
        let mut entries = Vec::with_capacity(calls.len());
        for (call, scene) in calls.iter().zip(resolve.stage.calls(calls)) {
            if Self::TUNES.contains(&call.kind.to_ascii_lowercase().as_str()) {
                continue;
            }
            let mut entry = self.call(call, script, resolve)?;
            match scene {
                SceneCall::Other => {}
                SceneCall::Move(change) => {
                    if entry.kind == SceneStage::WATCH {
                        entry.params.truncate(1);
                    } else {
                        Self::CAMERA.clone_into(&mut entry.kind);
                        entry.params.clear();
                    }
                    entry.params.push(MapParam::Camera(change));
                }
                SceneCall::Lost(name) => {
                    Self::CAMERA.clone_into(&mut entry.kind);
                    entry.params = vec![MapParam::Lost(LostName { lost: name })];
                }
                SceneCall::Folded => continue,
                SceneCall::Alone => {
                    self.not_run.insert(entry.kind.clone());
                    entry.params.clear();
                }
            }
            entries.push(entry);
        }
        Ok(entries)
    }

    /// The place of the team whose instances `script` runs for: the first team its conditions
    /// name of several instances, else the last of one, as `ScriptEngine::setConditionTeam`
    /// picks it, a template of fewer than 2 instances counting as one; none for no team.
    fn condition_team<'a>(script: &'a MapScript, resolve: &mut Resolve<'a>) -> Option<i64> {
        let named = (script.conditions.iter().flatten())
            .flat_map(|call| &call.params)
            .filter_map(|param| match param {
                ScriptParam::Value {
                    kind: ParamType::Team,
                    text,
                    ..
                } => Some(text.as_str()),
                _ => None,
            })
            .filter_map(|name| Some((name, *resolve.templates.get(name)?)));
        let mut single = None;
        let mut several = None;
        for (name, template) in named {
            if template.singleton || template.most_instances < 2 {
                single = Some(name);
            } else if several.is_none() {
                several = Some(name);
            }
        }
        let name = several.or(single)?;
        resolve.team_entries.contains_key(name).then(|| {
            let next = resolve.teams.len();
            let at = *resolve.teams.entry(name).or_insert(next);
            i64::try_from(at).expect("a place fits i64")
        })
    }

    /// The entry of the team `base`, of the template of its name: a singleton's, kept as the
    /// player's own team `team<player>` is, its creation's subroutine, as `runScript` finds it in
    /// the lists' order, its unit types, of those the package made, each other written down, its
    /// reinforcement, of no transport and no origin for a transport that delivers its payload from
    /// the air, written down, as no script flies its delivery (09-zero-hour.md, A reinforcement's
    /// delivery from the air), and, of a player's team, how its side builds and recruits it.
    fn team(&mut self, base: &TeamEntry, resolve: &Resolve<'_>) -> TeamEntry {
        let place = |at: usize| i64::try_from(at).expect("a place fits i64");
        let Some(template) = resolve.templates.get(base.name.as_str()) else {
            return base.clone();
        };
        let first = |places: &BTreeMap<ListName<'_>, usize>, name: &str| {
            let at = (places.get(&(false, name))).or_else(|| places.get(&(true, name)));
            at.copied().map(place)
        };
        let on_create = &template.scripts.on_create;
        let on_create = ScriptPlaces {
            script: first(&resolve.scripts, on_create),
            group: first(&resolve.groups, on_create),
        };
        let mut unit_type = |name: &str| match resolve.types.get(name) {
            Some(Some(unit_type)) => Some(unit_type.clone()),
            Some(None) => {
                self.no_type.insert(name.to_owned());
                None
            }
            None => None,
        };
        let members: Vec<TeamMember> = (template.units.iter())
            .filter_map(|units| {
                Some(TeamMember {
                    unit_type: unit_type(&units.kind)?,
                    least: i64::from(units.least),
                    most: i64::from(units.most),
                })
            })
            .collect();
        let delivers = resolve.delivers.contains(&template.transport);
        let transport = (!template.transport.is_empty() && !delivers)
            .then(|| unit_type(&template.transport))
            .flatten();
        let waypoint = |name: &str| resolve.waypoints.get(name).copied().map(place);
        let origin = waypoint(&template.origin).filter(|_| !delivers);
        if delivers && !members.is_empty() {
            self.delivers.insert(template.transport.clone());
        }
        let reinforcement = (!members.is_empty()).then_some(TeamReinforcement {
            origin,
            transport,
            starts_full: template.starts_full,
            transports_exit: template.transports_exit,
        });
        let condition = first(&resolve.scripts, &template.production_condition);
        let ai = base.player.map(|_| TeamAi {
            priority: i64::from(template.priority),
            rise: i64::from(template.priority_rise),
            fall: i64::from(template.priority_fall),
            recruitable: template.recruitable,
            home: waypoint(&template.home),
            idle_frames: (template.initial_idle_frames >= 1)
                .then(|| i64::from(template.initial_idle_frames)),
            condition,
            acts: template.executes_actions_on_create,
            most_instances: i64::from(template.most_instances),
            reinforces: template.auto_reinforce,
        });
        TeamEntry {
            singleton: template.singleton,
            kept: template.name == format!("team{}", template.owner),
            on_create: (on_create.script.is_some() || on_create.group.is_some())
                .then_some(on_create),
            members,
            reinforcement,
            ai,
            stance: (template.mood() != Mood::Normal)
                .then(|| resolve.rules.stance(template.mood()).clone()),
            ..base.clone()
        }
    }

    /// The call of `call`, of the script `script`: a kind the mode does not run with no
    /// parameter, written down, as is a kind of a side's parameter on a map of no players, whose
    /// sides name none; a kind it runs with each parameter as `MapParam` gives it, a
    /// unit's name of no unit written down when an object of the original holds it, then as
    /// `adjust` takes it; an error for parameters other than its kind's types, or a value the kind
    /// does not take.
    fn call<'a>(
        &mut self,
        call: &'a MapScriptCall,
        script: &str,
        resolve: &mut Resolve<'a>,
    ) -> Result<CallEntry, MapError> {
        let kind = call.kind.to_ascii_lowercase();
        let revealed = match call.params.as_slice() {
            [ScriptParam::Value { text, .. }] if kind == Self::UNDO_REVEAL => {
                resolve.reveals.get(text.as_str()).copied()
            }
            _ => None,
        };
        if let Some(revealed) = revealed {
            let entry = self.call(revealed, script, resolve)?;
            return Ok(CallEntry { kind, ..entry });
        }
        let sided = |run: &RunKind| run.params.contains(&ParamType::Side);
        let runs = |run: &&RunKind| run.name == kind && !(resolve.players.is_empty() && sided(run));
        let Some(run) = Self::RUN.iter().chain(&SceneStage::MOVES).find(runs) else {
            self.not_run.insert(kind.clone());
            return Ok(CallEntry {
                kind,
                params: Vec::new(),
            });
        };
        let refused = || MapError::ScriptParam(script.to_owned());
        let typed = |(param, &want): (&ScriptParam, &ParamType)| match param {
            ScriptParam::Point(_) => want == ParamType::Point,
            ScriptParam::Value { kind, .. } => *kind == want,
        };
        if call.params.len() != run.params.len() || !call.params.iter().zip(run.params).all(typed) {
            return Err(refused());
        }
        let place = |at: usize| i64::try_from(at).expect("a place fits i64");
        let lost = |text: &String| MapParam::Lost(LostName { lost: text.clone() });
        let mut params = Vec::with_capacity(call.params.len());
        for param in &call.params {
            let (kind, int, real, text) = match param {
                ScriptParam::Point([x, y, _]) => {
                    let ground = [x, y].map(|axis| game_float::to_num(*axis).ok());
                    let [Some(x), Some(y)] = ground else {
                        return Err(refused());
                    };
                    let point = axes::ground([x, y]).ok_or_else(refused)?;
                    params.push(MapParam::Point(PointParam { point }));
                    continue;
                }
                ScriptParam::Value {
                    kind,
                    int,
                    real,
                    text,
                } => (kind, int, real, text),
            };
            params.push(match kind {
                ParamType::Int | ParamType::LeftOrRight => MapParam::Int(i64::from(*int)),
                ParamType::Real | ParamType::Percent => {
                    MapParam::Decimal(game_float::to_num(*real).map_err(|_| refused())?)
                }
                ParamType::Angle => {
                    MapParam::Decimal(MapObject::degrees_of(*real).ok_or_else(refused)?)
                }
                ParamType::Comparison => {
                    let at = usize::try_from(*int).map_err(|_| refused())?;
                    MapParam::Operator(ParamType::COMPARISONS.get(at).ok_or_else(refused)?)
                }
                ParamType::Counter => {
                    let next = resolve.counters.len();
                    let counter = resolve.counters.entry((resolve.copy, text)).or_insert(next);
                    MapParam::Int(place(*counter))
                }
                ParamType::Flag => {
                    let next = resolve.flags.len();
                    let flag = resolve.flags.entry((resolve.copy, text)).or_insert(next);
                    MapParam::Int(place(*flag))
                }
                ParamType::Boolean => MapParam::Bool(*int != 0),
                // (`W3DView::shake`, whose last kind no editor offers)
                ParamType::ShakeIntensity => {
                    let at = usize::try_from(*int).map_err(|_| refused())?;
                    let kind = ShakeKind::ALL.get(at).ok_or_else(refused)?;
                    let strength = resolve.shakes.intensity(*kind);
                    MapParam::Decimal(game_float::to_num(strength).map_err(|_| refused())?)
                }
                ParamType::RadarEventType => MapParam::Int(i64::from(*int)),
                // One of `Relationship`'s three.
                ParamType::Relation if (0..=2).contains(int) => MapParam::Int(i64::from(*int)),
                ParamType::Relation => return Err(refused()),
                ParamType::AiMood => MapParam::Stance(StanceName {
                    stance: resolve.rules.stance(Mood::of(*int)).clone(),
                }),
                ParamType::Sound | ParamType::Dialog | ParamType::Music | ParamType::TextString => {
                    let names = match kind {
                        ParamType::Music => &mut resolve.music,
                        ParamType::TextString if run.name == Self::CAPTION => &mut resolve.captions,
                        _ => &mut resolve.sounds,
                    };
                    let next = names.len();
                    MapParam::Int(place(*names.entry(text).or_insert(next)))
                }
                ParamType::Script | ParamType::ScriptSubroutine => {
                    let named = (resolve.copy, text.as_str());
                    MapParam::Script(ScriptPlaces {
                        script: resolve.scripts.get(&named).copied().map(place),
                        group: resolve.groups.get(&named).copied().map(place),
                    })
                }
                ParamType::Side => match resolve.side(run, text) {
                    Some(at) => MapParam::Player(PlayerPlace { player: place(at) }),
                    None => lost(text),
                },
                ParamType::RevealName | ParamType::CommandButton => lost(text),
                ParamType::ObjectPanelFlag => {
                    match PanelFlag::named(text).and_then(FlagModifier::of) {
                        Some(flag) => MapParam::Flag(flag),
                        None => lost(text),
                    }
                }
                ParamType::Science => {
                    let next = resolve.sciences.len();
                    MapParam::Int(place(*resolve.sciences.entry(text).or_insert(next)))
                }
                // A set is one of its name in every copy, as the script engine keeps its sets by
                // name alone (`ScriptEngine::findAttackInfo`).
                ParamType::AttackPrioritySet => {
                    let next = resolve.priority_sets.len();
                    match resolve.priority_sets.get(text.as_str()) {
                        Some(&at) => MapParam::Int(place(at)),
                        None if next < Self::PRIORITY_SETS => {
                            resolve.priority_sets.insert(text, next);
                            MapParam::Int(place(next))
                        }
                        None => MapParam::Int(-1),
                    }
                }
                ParamType::CommandButtonAbility
                | ParamType::CommandButtonAllAbilities
                | ParamType::SpecialPower => {
                    let press = match kind {
                        ParamType::SpecialPower => ScriptPress::Power(text.clone()),
                        _ => ScriptPress::Button(text.clone()),
                    };
                    let next = resolve.presses.len();
                    let press = place(*resolve.presses.entry(press).or_insert(next));
                    MapParam::Press(PressPlace { press })
                }
                ParamType::ScienceAvailability => {
                    let named = |name: &&str| name.eq_ignore_ascii_case(text);
                    let at = ParamType::SCIENCE_AVAILABILITIES.iter().position(named);
                    MapParam::Int(place(at.ok_or_else(refused)?))
                }
                ParamType::Boundary => {
                    let at = usize::try_from(*int).ok();
                    match at.and_then(|at| *resolve.borders.get(at)?) {
                        Some(area) => MapParam::Border(BorderParam {
                            corners: [area.min(), area.max()],
                        }),
                        None => MapParam::Lost(LostName {
                            lost: int.to_string(),
                        }),
                    }
                }
                ParamType::Unit if text == Self::THIS_UNIT => MapParam::This(ThisParam {
                    this: RunsFor::Unit,
                }),
                ParamType::Team if text == Self::THIS_TEAM => MapParam::This(ThisParam {
                    this: RunsFor::Team,
                }),
                ParamType::Unit => {
                    let unit = resolve.by_name.get(text.as_str()).copied();
                    if unit.is_none() && resolve.objects.contains(text) {
                        self.no_unit.insert(text.clone());
                    }
                    let next = resolve.names.len();
                    let name = *resolve.names.entry(text).or_insert(next);
                    MapParam::Unit(UnitPlace {
                        name: place(name),
                        unit: unit.map(place),
                    })
                }
                ParamType::Team => {
                    if resolve.team_entries.contains_key(text.as_str()) {
                        let next = resolve.teams.len();
                        let at = *resolve.teams.entry(text).or_insert(next);
                        MapParam::Team(TeamPlace { team: place(at) })
                    } else {
                        lost(text)
                    }
                }
                ParamType::Waypoint => match resolve.waypoints.get(text.as_str()) {
                    Some(&at) => MapParam::Waypoint(WaypointPlace {
                        waypoint: place(at),
                    }),
                    None => lost(text),
                },
                ParamType::WaypointPath => MapParam::Path(PathLabel {
                    path: text.to_ascii_lowercase(),
                }),
                ParamType::TriggerArea => match resolve.area(text) {
                    Some(at) => {
                        if Self::WATCHES.contains(&run.name) {
                            self.watched.insert(at);
                        }
                        MapParam::Area(AreaPlace { area: place(at) })
                    }
                    None => lost(text),
                },
                ParamType::SurfacesAllowed => MapParam::Int(i64::from(*int)),
                ParamType::KindOfParam => match resolve.tag(text) {
                    Some(tag) => MapParam::Tag(TagName { tag: tag.clone() }),
                    None => lost(text),
                },
                ParamType::ObjectStatus if text.eq_ignore_ascii_case(Self::CAR_BOMB) => {
                    let tag = (resolve.rules).set_condition(SetKind::Weapon, SetCondition::CarBomb);
                    MapParam::Tag(TagName { tag: tag.clone() })
                }
                ParamType::ObjectStatus => {
                    self.not_run.insert(format!("{} {text}", run.name));
                    lost(text)
                }
                ParamType::ObjectTypeList => lost(text),
                ParamType::ObjectType if !Self::MAKES.contains(&run.name) => {
                    if let Some(&at) = resolve.lists.get(text.as_str()) {
                        MapParam::List(TypeListPlace { list: place(at) })
                    } else if let Some(unit_type) = resolve.named_types.get(text) {
                        MapParam::Type(TypeName {
                            unit_type: unit_type.clone(),
                        })
                    } else {
                        lost(text)
                    }
                }
                ParamType::ObjectType => match resolve.types.get(text) {
                    Some(Some(unit_type)) => MapParam::Type(TypeName {
                        unit_type: unit_type.clone(),
                    }),
                    Some(None) => {
                        self.no_type.insert(text.clone());
                        lost(text)
                    }
                    None => lost(text),
                },
                _ => return Err(refused()),
            });
        }
        if Self::LISTS.contains(&run.name) {
            let member = ScriptParam::listing(&call.params)
                .and_then(|listing| resolve.members.get(&listing))
                .map(|&at| MapParam::Member(MemberPlace { member: place(at) }));
            params = vec![member.unwrap_or_else(|| params.swap_remove(0))];
        }
        if Self::BUTTONS.contains(&run.name) {
            let button = Self::script_button(&call.params).map(|button| {
                let next = resolve.buttons.len();
                let button = place(*resolve.buttons.entry(button).or_insert(next));
                MapParam::Button(ButtonPlace { button })
            });
            params = vec![button.unwrap_or_else(|| params.swap_remove(0))];
        }
        if run.name == Self::REVEAL {
            params.truncate(3);
        }
        if run.name == Self::TUNNELS {
            // Its inner attack's and its outer attack's (`AITNGuardInnerState::onEnter`,
            // `AITNGuardOuterState::onEnter`).
            let frames = i64::from(resolve.guard_chase_ms) * Self::FRAMES_PER_SECOND / 1000;
            params.push(MapParam::Int(2 * frames));
        }
        resolve
            .adjust(&kind, &call.params, &mut params)
            .ok_or_else(refused)?;
        Ok(CallEntry { kind, params })
    }

    /// The button a call of `BUTTONS` of `params` names; none for one added at no place of a
    /// command set, which adds none (`doAddCommandBarButton`).
    fn script_button(params: &[ScriptParam]) -> Option<ScriptButton> {
        let [
            ScriptParam::Value { text: button, .. },
            ScriptParam::Value { text: object, .. },
            at @ ..,
        ] = params
        else {
            return None;
        };
        let place = match at {
            [ScriptParam::Value { int, .. }] => {
                let place = u8::try_from(*int).ok();
                Some(place.filter(|place| Self::SET_PLACES.contains(place))?)
            }
            _ => None,
        };
        Some(ScriptButton {
            object: object.clone(),
            button: button.clone(),
            place,
        })
    }

    /// `value`, a whole `f32`, as the game's `Int`; none past one.
    fn whole(value: f32) -> Option<i64> {
        // An `i32`'s range, whose ends, ±2³¹, an `f32` holds exactly.
        let least = i32::MIN as f32;
        let range = least..-least;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a whole `f32` within an `i32`"
        )]
        range.contains(&value).then(|| i64::from(value as i32))
    }
}

impl<'a> Resolve<'a> {
    /// Turns `params`, of a call of `kind` whose parameters the file gives as `raw`, into what
    /// the mode takes, none for a value it does not take: a dock's value into the money of its
    /// boxes, `ceil(value / box_value)` of them, none below 0, as
    /// `SupplyWarehouseDockUpdate::setCashValue` stores boxes (09-zero-hour.md, A dock's value is
    /// its boxes' money); a timer's seconds into its frames, `ceil(s × 1000 × 0.03)` in `f32`, as
    /// `setTimer` counts them; a random timer's seconds into whole seconds, cut toward 0, as
    /// `GameLogicRandomValue` takes integers, of 0 to `RANDOM_SECONDS_MAX` (09-zero-hour.md, A draw
    /// is the script's stream); a fade's levels, of 0 to 1, as they are, and its frames, 0 or
    /// more, into milliseconds, `floor(f × 1000 / 30)`, which the mode's ticks of 30 a second
    /// round up to the frames again, and a gray's frames alike; a volume's percent into a share, 0
    /// or more, as `doSoundOverrideVolume` divides it by 100, a class's held within 0 to 1, as
    /// `doAudioSetVolume` holds it; whether the music before fades out, and the music in, into the
    /// milliseconds each fade takes, 0 for none; a wreck's seconds into the milliseconds of its whole
    /// frames, -1 for less than none, its own time; a tremor's degrees, seconds and radius,
    /// each 0 or more, the seconds into milliseconds; the radius of a reveal or a shroud, 0 or more;
    /// and a caption's milliseconds, 0 or more.
    fn adjust(&self, kind: &str, raw: &[ScriptParam], params: &mut [MapParam]) -> Option<()> {
        let real = |at: usize| match raw.get(at)? {
            ScriptParam::Value {
                kind: ParamType::Real,
                real,
                ..
            } => Some(*real),
            _ => None,
        };
        match kind {
            MapScripts::WAREHOUSE => {
                if let Some(MapParam::Int(value)) = params.get_mut(1) {
                    let box_value = NonZeroU64::from(self.box_value);
                    let boxes = u64::try_from(*value).unwrap_or(0).div_ceil(box_value.get());
                    let money = boxes * box_value.get();
                    *value = i64::try_from(money).expect("whole boxes of an `i32` value fit i64");
                }
            }
            MapScripts::MSEC_TIMER | MapScripts::ADD_MSEC_TIMER => {
                let at = usize::from(kind == MapScripts::MSEC_TIMER);
                let frames = (real(at)? * 1000.0 * MapScripts::FRAMES_PER_MS).ceil();
                *params.get_mut(at)? = MapParam::Int(MapScripts::whole(frames)?);
            }
            MapScripts::RANDOM_MSEC_TIMER => {
                for at in [1, 2] {
                    let seconds = MapScripts::whole(real(at)?.trunc())?;
                    if !(0..=MapScripts::RANDOM_SECONDS_MAX).contains(&seconds) {
                        return None;
                    }
                    *params.get_mut(at)? = MapParam::Int(seconds);
                }
            }
            MapScripts::MUSIC => {
                for param in params.get_mut(1..3)? {
                    let MapParam::Bool(fades) = *param else {
                        return None;
                    };
                    let ms = if fades { self.music_fade_ms } else { 0 };
                    *param = MapParam::Int(ms.into());
                }
            }
            MapScripts::WRECK_TIME => {
                let seconds = real(0)?;
                let ms = if seconds < 0.0 {
                    -1
                } else {
                    let frames = MapScripts::whole((seconds * 30.0).trunc())?;
                    frames * 1000 / MapScripts::FRAMES_PER_SECOND
                };
                *params.first_mut()? = MapParam::Int(ms);
            }
            MapScripts::CAPTION => {
                if !matches!(params.get(1)?, MapParam::Int(0..)) {
                    return None;
                }
            }
            MapScripts::TREMOR => {
                for at in 1..=3 {
                    if real(at)? < 0.0 {
                        return None;
                    }
                }
                let ms = MapScripts::whole((real(2)? * 1000.0).round())?;
                *params.get_mut(2)? = MapParam::Int(ms);
            }
            MapScripts::REVEAL | "map_reveal_at_waypoint" | "map_shroud_at_waypoint" => {
                if real(1)? < 0.0 {
                    return None;
                }
            }
            gray if MapScripts::GRAYS.contains(&gray) => {
                MapScripts::frames_to_ms(params.get_mut(..1)?)?;
            }
            class if MapScripts::CLASS_VOLUMES.contains(&class) => {
                let share = (real(0)? / 100.0).clamp(0.0, 1.0);
                *params.first_mut()? = MapParam::Decimal(game_float::to_num(share).ok()?);
            }
            MapScripts::VOLUME => {
                let share = real(1)? / 100.0;
                if share < 0.0 {
                    return None;
                }
                *params.get_mut(1)? = MapParam::Decimal(game_float::to_num(share).ok()?);
            }
            fade if fade.starts_with(MapScripts::FADE) => {
                for at in [0, 1] {
                    if !(0.0..=1.0).contains(&real(at)?) {
                        return None;
                    }
                }
                MapScripts::frames_to_ms(params.get_mut(2..5)?)?;
            }
            _ => {}
        }
        Some(())
    }

    /// The place of the player `name` names, as `getPlayerFromAsciiString` finds one, by its exact
    /// name: `<Local Player>` the person, `<This Player>` the list's own; none of no player.
    fn player(&self, name: &str) -> Option<usize> {
        match name {
            "<Local Player>" => self.person,
            "<This Player>" => self.this,
            name => self.players.get(name).copied(),
        }
    }

    /// The place of the player the parameter `name` of a call of `run` names: the person where it
    /// names none to reveal or shroud the map for.
    fn side(&self, run: &RunKind, name: &str) -> Option<usize> {
        let person = self
            .person
            .filter(|_| run.name.starts_with(MapScripts::SHROUDS));
        self.player(name).or(person)
    }

    /// Keeps the first call of `lists` that makes the reveal of each name.
    fn name_reveals(&mut self, lists: &[RunList<'a>]) {
        for call in lists.iter().flat_map(|run| run.list.calls()) {
            if !call.kind.eq_ignore_ascii_case(MapScripts::REVEAL) {
                continue;
            }
            if let Some(ScriptParam::Value { text, .. }) = call.params.get(3) {
                self.reveals.entry(text).or_insert(call);
            }
        }
    }

    /// The place of the area `name` names among the map's, its first of the name, a perimeter of the
    /// list's own player by the area it is; none of no area.
    fn area(&self, name: &str) -> Option<usize> {
        let own = MapScripts::PERIMETERS.iter().find(|(own, _)| *own == name);
        let name = match own {
            Some((_, area)) => self.this.map(|_| *area)?,
            None => name,
        };
        self.areas.get(name).copied()
    }

    /// The tag of the kind of `KindOf` `name` names; none of one no tag says.
    fn tag(&self, name: &str) -> Option<&'a DeclaredName> {
        let kind = ObjectKind::named(&name.to_ascii_lowercase())?;
        let tags = self.rules.kind_tags();
        (tags.into_iter().find(|&(of, _)| of == kind)).map(|(_, tag)| tag)
    }

    /// The lists of types the calls of `lists` fill, each of the types a call may put in it, whose
    /// places it keeps, but those of a template the original does not define.
    fn lists(&mut self, lists: &[RunList<'a>]) -> Vec<TypeListEntry> {
        let calls = lists.iter().flat_map(|run| run.list.calls());
        let mut types: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for call in calls {
            let kind = call.kind.to_ascii_lowercase();
            if MapScripts::LISTS.contains(&kind.as_str())
                && let Some((list, of_type)) = ScriptParam::listing(&call.params)
            {
                types.entry(list).or_default().insert(of_type);
            }
        }
        let mut entries = Vec::with_capacity(types.len());
        for (at, (list, types)) in types.into_iter().enumerate() {
            self.lists.insert(list, at);
            let start = self.members.len();
            let mut named = Vec::with_capacity(types.len());
            for of_type in types {
                if let Some(unit_type) = self.named_types.get(of_type) {
                    self.members.insert((list, of_type), start + named.len());
                    named.push(unit_type.clone());
                }
            }
            entries.push(TypeListEntry {
                start,
                types: named,
            });
        }
        entries
    }

    /// Places the first script and the first group of each name of `lists`, of the scripts the
    /// match keeps, in the order `MapScripts::list` adds them.
    fn place(&mut self, lists: &[RunList<'a>]) {
        let mut scripts = 0;
        let mut groups = 0;
        for &RunList { copy, list, .. } in lists {
            let grouped = list.groups.iter().flat_map(|group| &group.scripts);
            for script in list.scripts.iter().chain(grouped) {
                if script.unnamed.is_none() {
                    self.scripts.entry((copy, &script.name)).or_insert(scripts);
                    scripts += 1;
                }
            }
            for group in &list.groups {
                self.groups.entry((copy, &group.name)).or_insert(groups);
                groups += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests;
