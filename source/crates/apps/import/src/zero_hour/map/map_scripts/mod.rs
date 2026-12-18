//! A multiplayer map's own scripts, which the import converts to the map's data file and the
//! rules package's mode runs (09-zero-hour.md, A map's scripts run as its mode's).

use std::collections::{BTreeMap, BTreeSet};
use std::num::{NonZeroU32, NonZeroU64};

use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_mode::PlacedUnitData;
use campfire_script::{Audience, StateDecl, StateFieldDecl, StateType};
use serde::Serialize;

use crate::zero_hour::error::MapError;
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::map::map_script_list::MapScriptList;
use crate::zero_hour::format::map::map_script_list::map_script::{MapScript, MapScriptCall};
use crate::zero_hour::format::map::map_script_list::script_param::{ParamType, ScriptParam};
use crate::zero_hour::format::map::map_side::MapSide;

/// The scripts a multiplayer match of a map runs, as its data file holds them, in the order a
/// frame runs them, their groups, how many counters and timers they name, and the sounds they
/// play, each by its place, as `S`: the game's name of each as the import reads them, then what
/// the package made of it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct MapScriptsFile<S> {
    pub(crate) scripts: Vec<ScriptEntry>,
    pub(crate) groups: Vec<GroupEntry>,
    pub(crate) counters: usize,
    pub(crate) sounds: Vec<S>,
}

/// A script: its name, its group's place among the file's groups, none outside a group, its
/// flags, whether it runs at the normal level, which a multiplayer match plays its map's scripts
/// at, the frames between two of its evaluations, 0 for every frame, its conditions as a list of
/// lists, any one of which holds when all of its own hold, its actions, and its actions when its
/// conditions do not hold.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct ScriptEntry {
    pub(crate) name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) group: Option<usize>,
    pub(crate) active: bool,
    pub(crate) one_shot: bool,
    pub(crate) subroutine: bool,
    pub(crate) normal: bool,
    pub(crate) delay_frames: i64,
    pub(crate) conditions: Vec<Vec<CallEntry>>,
    pub(crate) actions: Vec<CallEntry>,
    pub(crate) actions_false: Vec<CallEntry>,
}

/// A group of scripts: its name, and whether it is active and a subroutine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct GroupEntry {
    pub(crate) name: String,
    pub(crate) active: bool,
    pub(crate) subroutine: bool,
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

/// A parameter as the mode reads it: a whole number, which a counter's and a sound's place are
/// too; a decimal; a comparison's operator; a named unit, by its place among the map's units, a
/// table `{ unit = <place> }`; a name of no unit of the map, as the original names it, a table
/// `{ lost = "<name>" }`, which names no place; or the places of the script and the group a
/// script's name names, a table of `script` and `group`, each absent where none holds the name.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub(crate) enum MapParam {
    Int(i64),
    Decimal(Num),
    Operator(&'static str),
    Unit(UnitPlace),
    Lost(LostName),
    Script(ScriptPlaces),
}

/// A named unit's place among the map's units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct UnitPlace {
    pub(crate) unit: i64,
}

/// A name of no unit, or of no sound, of the package's, as the original names it.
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

/// A sound of a map's scripts as its data file names it: a table `{ sound = "<name>" }` of the
/// package's sound of the game's event, or `{ lost = "<name>" }` of the game's name of an event
/// the import made none of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub(crate) enum NamedSound {
    Sound { sound: DeclaredName },
    Lost(LostName),
}

/// What the import made of a map's scripts: its data file, none for a map whose match runs no
/// script, the kinds it keeps that the mode does not run, the names of the original's objects its
/// scripts name that the map's import made no unit of, and the names of the scripts it drops for a
/// call that names no kind.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct MapScripts {
    pub(crate) file: Option<MapScriptsFile<String>>,
    pub(crate) not_run: BTreeSet<String>,
    pub(crate) no_unit: BTreeSet<String>,
    pub(crate) unnamed: BTreeSet<String>,
}

/// A kind of condition or action the rules package's mode runs: its name, the original's in lower
/// case, and the types of its parameters, as its template gives them (`ScriptEngine::init`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RunKind {
    pub(crate) name: &'static str,
    params: &'static [ParamType],
}

/// What a map's scripts' parameters resolve by: the map's units, whose names a script calls a
/// unit by, the names the original's objects hold, units or not, and the money of a supply box.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ScriptNames<'a> {
    pub(crate) units: &'a [PlacedUnitData],
    pub(crate) objects: &'a BTreeSet<String>,
    pub(crate) box_value: NonZeroU32,
}

/// A name of a script, a group, a counter or a sound of one list: whether its list is the first
/// human's copy, whose names of scripts and counters its qualifier sets apart from the others'
/// (`Parameter::qualify`), and its name.
type ListName<'a> = (bool, &'a str);

/// `ScriptNames` as the conversion reads them: each named unit's place by its name; the places of
/// the first script and the first group of each name; each counter's and each sound's place, by
/// its first use, as `allocateCounter` makes a counter; and whether the list converting is the
/// copy.
#[derive(Debug)]
struct Resolve<'a> {
    by_name: BTreeMap<&'a str, usize>,
    objects: &'a BTreeSet<String>,
    box_value: NonZeroU32,
    scripts: BTreeMap<ListName<'a>, usize>,
    groups: BTreeMap<ListName<'a>, usize>,
    counters: BTreeMap<ListName<'a>, usize>,
    sounds: BTreeMap<&'a str, usize>,
    copy: bool,
}

impl MapScripts {
    /// The kinds of the conditions, then of the actions, that the rules package's mode runs,
    /// `packages/zero-hour/scripts/mode.rhai`, whose test finds each there.
    pub(crate) const RUN: [RunKind; 25] = {
        use ParamType::{Comparison, Counter, Int, Real, Script, Sound, Unit};
        const FADE: &[ParamType] = &[Real, Real, Int, Int, Int];
        const fn kind(name: &'static str, params: &'static [ParamType]) -> RunKind {
            RunKind { name, params }
        }
        [
            kind("condition_true", &[]),
            kind("named_destroyed", &[Unit]),
            kind("timer_expired", &[Counter]),
            kind("counter", &[Counter, Comparison, Int]),
            kind("named_kill", &[Unit]),
            kind("named_damage", &[Unit, Int]),
            kind("named_delete", &[Unit]),
            kind(Self::WAREHOUSE, &[Unit, Int]),
            kind("set_timer", &[Counter, Int]),
            kind(Self::MSEC_TIMER, &[Counter, Real]),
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
            kind("play_sound_effect", &[Sound]),
            kind(Self::VOLUME, &[Sound, Real]),
        ]
    };

    /// The action that sets a supply dock's value.
    const WAREHOUSE: &str = "warehouse_set_value";

    /// The action that sets a timer of seconds.
    const MSEC_TIMER: &str = "set_millisecond_timer";

    /// The action that sets a timer of a random whole number of seconds.
    const RANDOM_MSEC_TIMER: &str = "set_random_msec_timer";

    /// The action that sets a sound's volume.
    const VOLUME: &str = "audio_override_volume_type";

    /// The prefix of the actions that set the fade.
    const FADE: &str = "camera_fade_";

    /// The mode's timer that runs the map's scripts each tick.
    pub(crate) const TIMER: &str = "map_scripts";

    /// The fields of the mode's state that hold what the map's scripts change, none sent to a
    /// client: the frames run, and, by place, whether each script and each group is active, the
    /// frame each script is next evaluated at, and each counter's value and whether it counts
    /// down, a timer (09-zero-hour.md, The scripts' memory is the mode's state).
    pub(crate) fn state() -> BTreeMap<DeclaredName, StateFieldDecl> {
        let field = |kind| StateFieldDecl {
            decl: StateDecl::new(kind, None).expect("a type's zero is its default"),
            audience: Audience::None,
        };
        [
            ("map_frame", StateType::Int),
            ("map_active", StateType::BoolList),
            ("map_next", StateType::IntList),
            ("map_groups", StateType::BoolList),
            ("map_counters", StateType::IntList),
            ("map_timers", StateType::BoolList),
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

    /// The frames of a second (`LOGICFRAMES_PER_SECOND`), as a script's delay counts them.
    const FRAMES_PER_SECOND: i64 = 30;

    /// The frames of a millisecond, `LOGICFRAMES_PER_MSEC_REAL`, as the game's `f32` holds it.
    const FRAMES_PER_MS: f32 = 30.0 / 1000.0;

    /// The most seconds a random timer of seconds draws from, whose frames fit the `i32` a timer
    /// counts in: `i32::MAX / 30`.
    const RANDOM_SECONDS_MAX: i64 = 71_582_788;

    /// The scripts a multiplayer match of the map of `sides` runs, as `prepareForMP_or_Skirmish`
    /// and `Player::initFromDict` leave them: the lists of the sides of the civilian faction,
    /// each once, in the sides' order, then the first of them again, as the first human player
    /// takes a copy of it, whose names of scripts, teams, counters and flags its qualifier sets
    /// apart; every other side's list is dropped with its side, but for the last side left, which
    /// the game keeps. A unit's name resolves by `names`; an error for a parameter the mode reads
    /// of a type it does not, or of a value its kind does not take.
    pub(crate) fn convert(sides: &[MapSide], names: ScriptNames<'_>) -> Result<Self, MapError> {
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
        let lists: Vec<(bool, &MapScriptList)> = (kept.iter().map(|side| (false, &side.scripts)))
            .chain(copied.map(|side| (true, &side.scripts)))
            .collect();
        let mut resolve = Resolve {
            by_name: (names.units.iter().enumerate())
                .filter_map(|(at, unit)| Some((unit.name.as_deref()?, at)))
                .collect(),
            objects: names.objects,
            box_value: names.box_value,
            scripts: BTreeMap::new(),
            groups: BTreeMap::new(),
            counters: BTreeMap::new(),
            sounds: BTreeMap::new(),
            copy: false,
        };
        resolve.place(&lists);
        let mut converted = Self::default();
        let mut file = MapScriptsFile {
            scripts: Vec::new(),
            groups: Vec::new(),
            counters: 0,
            sounds: Vec::new(),
        };
        for &(copy, list) in &lists {
            resolve.copy = copy;
            converted.list(list, &mut resolve, &mut file)?;
        }
        file.counters = resolve.counters.len();
        let mut sounds = vec![String::new(); resolve.sounds.len()];
        for (name, place) in resolve.sounds {
            name.clone_into(&mut sounds[place]);
        }
        file.sounds = sounds;
        if !file.scripts.is_empty() {
            converted.file = Some(file);
        }
        Ok(converted)
    }

    /// The faction of the sides whose scripts a multiplayer match keeps.
    const CIVILIAN: &str = "FactionCivilian";

    /// Adds the scripts of `list` to `file`: those outside a group, then each group's; a script
    /// of a call that names no kind is dropped, written down, as the mode cannot tell what it does.
    fn list<'a>(
        &mut self,
        list: &'a MapScriptList,
        resolve: &mut Resolve<'a>,
        file: &mut MapScriptsFile<String>,
    ) -> Result<(), MapError> {
        for script in &list.scripts {
            if self.named(script) {
                let entry = self.script(script, None, resolve)?;
                file.scripts.push(entry);
            }
        }
        for group in &list.groups {
            let place = file.groups.len();
            file.groups.push(GroupEntry {
                name: group.name.clone(),
                active: group.active,
                subroutine: group.subroutine,
            });
            for script in &group.scripts {
                if self.named(script) {
                    let entry = self.script(script, Some(place), resolve)?;
                    file.scripts.push(entry);
                }
            }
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
        Ok(ScriptEntry {
            name: script.name.clone(),
            group,
            active: script.active,
            one_shot: script.one_shot,
            subroutine: script.subroutine,
            normal: script.normal,
            delay_frames: i64::from(script.delay_s) * Self::FRAMES_PER_SECOND,
            conditions,
            actions: calls(&script.actions)?,
            actions_false: calls(&script.actions_false)?,
        })
    }

    /// The call of `call`, of the script `script`: a kind the mode does not run with no
    /// parameter, written down; a kind it runs with each parameter as `MapParam` gives it, a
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
        let Some(run) = Self::RUN.iter().find(|run| run.name == kind) else {
            self.not_run.insert(kind.clone());
            return Ok(CallEntry {
                kind,
                params: Vec::new(),
            });
        };
        let refused = || MapError::ScriptParam(script.to_owned());
        let typed = |(param, &want): (&ScriptParam, &ParamType)| matches!(param, ScriptParam::Value { kind, .. } if *kind == want);
        if call.params.len() != run.params.len() || !call.params.iter().zip(run.params).all(typed) {
            return Err(refused());
        }
        let place = |at: usize| i64::try_from(at).expect("a place fits i64");
        let mut params = Vec::with_capacity(call.params.len());
        for param in &call.params {
            let ScriptParam::Value {
                kind,
                int,
                real,
                text,
            } = param
            else {
                return Err(refused());
            };
            params.push(match kind {
                ParamType::Int => MapParam::Int(i64::from(*int)),
                ParamType::Real => {
                    MapParam::Decimal(game_float::to_num(*real).map_err(|_| refused())?)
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
                ParamType::Sound => {
                    let next = resolve.sounds.len();
                    MapParam::Int(place(*resolve.sounds.entry(text).or_insert(next)))
                }
                ParamType::Script => {
                    let named = (resolve.copy, text.as_str());
                    MapParam::Script(ScriptPlaces {
                        script: resolve.scripts.get(&named).copied().map(place),
                        group: resolve.groups.get(&named).copied().map(place),
                    })
                }
                ParamType::Unit => {
                    if let Some(&at) = resolve.by_name.get(text.as_str()) {
                        MapParam::Unit(UnitPlace { unit: place(at) })
                    } else {
                        if resolve.objects.contains(text) {
                            self.no_unit.insert(text.clone());
                        }
                        MapParam::Lost(LostName { lost: text.clone() })
                    }
                }
                _ => return Err(refused()),
            });
        }
        Self::adjust(&kind, &call.params, &mut params, resolve.box_value).ok_or_else(refused)?;
        Ok(CallEntry { kind, params })
    }

    /// Turns `params`, of a call of `kind` whose parameters the file gives as `raw`, into what
    /// the mode takes, none for a value it does not take: a dock's value into the money of its
    /// boxes, `ceil(value / box_value)` of them, none below 0, as
    /// `SupplyWarehouseDockUpdate::setCashValue` stores boxes (09-zero-hour.md, A dock's value is
    /// its boxes' money); a timer's seconds into its frames, `ceil(s × 1000 × 0.03)` in `f32`, as
    /// `setTimer` counts them; a random timer's seconds into whole seconds, cut toward 0, as
    /// `GameLogicRandomValue` takes integers, of 0 to `RANDOM_SECONDS_MAX` (09-zero-hour.md, A draw
    /// is the script's stream); a fade's levels, of 0 to 1, as they are, and its frames, 0 or
    /// more, into milliseconds, `floor(f × 1000 / 30)`, which the mode's ticks of 30 a second
    /// round up to the frames again; and a volume's percent into a share, 0 or more, as
    /// `doSoundOverrideVolume` divides it by 100.
    fn adjust(
        kind: &str,
        raw: &[ScriptParam],
        params: &mut [MapParam],
        box_value: NonZeroU32,
    ) -> Option<()> {
        let real = |at: usize| match raw.get(at)? {
            ScriptParam::Value {
                kind: ParamType::Real,
                real,
                ..
            } => Some(*real),
            _ => None,
        };
        match kind {
            Self::WAREHOUSE => {
                if let Some(MapParam::Int(value)) = params.get_mut(1) {
                    let box_value = NonZeroU64::from(box_value);
                    let boxes = u64::try_from(*value).unwrap_or(0).div_ceil(box_value.get());
                    let money = boxes * box_value.get();
                    *value = i64::try_from(money).expect("whole boxes of an `i32` value fit i64");
                }
            }
            Self::MSEC_TIMER => {
                let frames = (real(1)? * 1000.0 * Self::FRAMES_PER_MS).ceil();
                *params.get_mut(1)? = MapParam::Int(Self::whole(frames)?);
            }
            Self::RANDOM_MSEC_TIMER => {
                for at in [1, 2] {
                    let seconds = Self::whole(real(at)?.trunc())?;
                    if !(0..=Self::RANDOM_SECONDS_MAX).contains(&seconds) {
                        return None;
                    }
                    *params.get_mut(at)? = MapParam::Int(seconds);
                }
            }
            Self::VOLUME => {
                let share = real(1)? / 100.0;
                if share < 0.0 {
                    return None;
                }
                *params.get_mut(1)? = MapParam::Decimal(game_float::to_num(share).ok()?);
            }
            fade if fade.starts_with(Self::FADE) => {
                for at in [0, 1] {
                    if !(0.0..=1.0).contains(&real(at)?) {
                        return None;
                    }
                }
                for param in params.get_mut(2..5)? {
                    let MapParam::Int(frames) = param else {
                        return None;
                    };
                    if *frames < 0 {
                        return None;
                    }
                    *frames = *frames * 1000 / Self::FRAMES_PER_SECOND;
                }
            }
            _ => {}
        }
        Some(())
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
    /// Places the first script and the first group of each name of `lists`, of the scripts the
    /// match keeps, in the order `MapScripts::list` adds them.
    fn place(&mut self, lists: &[(bool, &'a MapScriptList)]) {
        let mut scripts = 0;
        let mut groups = 0;
        for &(copy, list) in lists {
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

impl MapScriptsFile<String> {
    /// The file with each sound as the package names the game's, by `sounds`, and each the
    /// package made none of lost.
    pub(crate) fn named(
        self,
        sounds: &BTreeMap<String, Option<DeclaredName>>,
    ) -> MapScriptsFile<NamedSound> {
        let named = |lost: String| match sounds.get(&lost) {
            Some(Some(sound)) => NamedSound::Sound {
                sound: sound.clone(),
            },
            _ => NamedSound::Lost(LostName { lost }),
        };
        MapScriptsFile {
            scripts: self.scripts,
            groups: self.groups,
            counters: self.counters,
            sounds: self.sounds.into_iter().map(named).collect(),
        }
    }
}

#[cfg(test)]
mod tests;
