//! A multiplayer map's own scripts, which the import converts to the map's data file and the
//! rules package's mode runs (map-scripts.md, A map's scripts run as its mode's).

use std::collections::{BTreeMap, BTreeSet};
use std::num::{NonZeroU32, NonZeroU64};

use campfire_common::DeclaredName;
use campfire_mode::PlacedUnitData;
use campfire_script::{Audience, StateDecl, StateFieldDecl, StateType};
use serde::Serialize;

use crate::zero_hour::error::MapError;
use crate::zero_hour::format::map::map_script_list::MapScriptList;
use crate::zero_hour::format::map::map_script_list::map_script::{MapScript, MapScriptCall};
use crate::zero_hour::format::map::map_script_list::script_param::{ParamType, ScriptParam};
use crate::zero_hour::format::map::map_side::MapSide;

/// The scripts a multiplayer match of a map runs, as its data file holds them, in the order a
/// frame runs them, and their groups.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct MapScriptsFile {
    pub(crate) scripts: Vec<ScriptEntry>,
    pub(crate) groups: Vec<GroupEntry>,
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct CallEntry {
    pub(crate) kind: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) params: Vec<MapParam>,
}

/// A parameter as the mode reads it: a whole number; a named unit, by its place among the map's
/// units, a table `{ unit = <place> }`; or a name of no unit of the map, as the original names it,
/// a table `{ lost = "<name>" }`, which names no place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub(crate) enum MapParam {
    Int(i64),
    Unit(UnitPlace),
    Lost(LostUnit),
}

/// A named unit's place among the map's units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct UnitPlace {
    pub(crate) unit: i64,
}

/// A unit's name of no unit of the map.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct LostUnit {
    pub(crate) lost: String,
}

/// What the import made of a map's scripts: its data file, none for a map whose match runs no
/// script, the kinds it keeps that the mode does not run, the names of the original's objects its
/// scripts name that the map's import made no unit of, and the names of the scripts it drops for a
/// call that names no kind.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct MapScripts {
    pub(crate) file: Option<MapScriptsFile>,
    pub(crate) not_run: BTreeSet<String>,
    pub(crate) no_unit: BTreeSet<String>,
    pub(crate) unnamed: BTreeSet<String>,
}

/// What a map's scripts' parameters resolve by: the map's units, whose names a script calls a
/// unit by, the names the original's objects hold, units or not, and the money of a supply box.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ScriptNames<'a> {
    pub(crate) units: &'a [PlacedUnitData],
    pub(crate) objects: &'a BTreeSet<String>,
    pub(crate) box_value: NonZeroU32,
}

/// `ScriptNames` as the conversion reads them: each named unit's place by its name.
#[derive(Debug)]
struct Resolve<'a> {
    by_name: BTreeMap<&'a str, usize>,
    objects: &'a BTreeSet<String>,
    box_value: NonZeroU32,
}

impl MapScripts {
    /// The kinds of the conditions, then of the actions, that the rules package's mode runs,
    /// `packages/zero-hour/scripts/mode.rhai`, whose test finds each there.
    pub(crate) const RUN: [&str; 6] = [
        "condition_true",
        "named_destroyed",
        "named_kill",
        "named_damage",
        "named_delete",
        Self::WAREHOUSE,
    ];

    /// The action that sets a supply dock's value.
    const WAREHOUSE: &str = "warehouse_set_value";

    /// The mode's timer that runs the map's scripts each tick.
    pub(crate) const TIMER: &str = "map_scripts";

    /// The fields of the mode's state that hold what the map's scripts change, none sent to a
    /// client: the frames run, and, by place, whether each script and each group is active and
    /// the frame each script is next evaluated at (map-scripts.md, The scripts' memory is the
    /// mode's state).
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

    /// The scripts a multiplayer match of the map of `sides` runs, as `prepareForMP_or_Skirmish`
    /// and `Player::initFromDict` leave them: the lists of the sides of the civilian faction,
    /// each once, in the sides' order, then the first of them again, as the first human player
    /// takes a copy of it, whose names of scripts, teams, counters and flags its qualifier sets
    /// apart; every other side's list is dropped with its side, but for the last side left, which
    /// the game keeps. A unit's name resolves by `names`; an error for a parameter the mode reads
    /// of a type it does not.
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
        let resolve = Resolve {
            by_name: (names.units.iter().enumerate())
                .filter_map(|(at, unit)| Some((unit.name.as_deref()?, at)))
                .collect(),
            objects: names.objects,
            box_value: names.box_value,
        };
        let mut converted = Self::default();
        let mut file = MapScriptsFile {
            scripts: Vec::new(),
            groups: Vec::new(),
        };
        for list in kept.iter().chain(copied.iter()).map(|side| &side.scripts) {
            converted.list(list, &resolve, &mut file)?;
        }
        if !file.scripts.is_empty() {
            converted.file = Some(file);
        }
        Ok(converted)
    }

    /// The faction of the sides whose scripts a multiplayer match keeps.
    const CIVILIAN: &str = "FactionCivilian";

    /// Adds the scripts of `list` to `file`: those outside a group, then each group's; a script
    /// of a call that names no kind is dropped, written down, as the mode cannot tell what it does.
    fn list(
        &mut self,
        list: &MapScriptList,
        resolve: &Resolve<'_>,
        file: &mut MapScriptsFile,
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
    fn script(
        &mut self,
        script: &MapScript,
        group: Option<usize>,
        resolve: &Resolve<'_>,
    ) -> Result<ScriptEntry, MapError> {
        let mut calls = |calls: &[MapScriptCall]| {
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
    /// parameter, written down; a kind it runs with each parameter, a whole number of an integer
    /// and a unit's place of a unit's name, or a lost name, written down when an object of the
    /// original holds it; an error for a parameter of another type. A dock's value is the money
    /// of its boxes, `ceil(value / box value)` of them, none below 0, as
    /// `SupplyWarehouseDockUpdate::setCashValue` stores boxes.
    fn call(
        &mut self,
        call: &MapScriptCall,
        script: &str,
        resolve: &Resolve<'_>,
    ) -> Result<CallEntry, MapError> {
        let kind = call.kind.to_ascii_lowercase();
        if !Self::RUN.contains(&kind.as_str()) {
            self.not_run.insert(kind.clone());
            return Ok(CallEntry {
                kind,
                params: Vec::new(),
            });
        }
        let refused = || MapError::ScriptParam(script.to_owned());
        let params = call.params.iter().map(|param| {
            let ScriptParam::Value {
                kind, int, text, ..
            } = param
            else {
                return Err(refused());
            };
            match kind {
                ParamType::Int => Ok(MapParam::Int(i64::from(*int))),
                ParamType::Unit => {
                    if let Some(&at) = resolve.by_name.get(text.as_str()) {
                        let unit = i64::try_from(at).expect("a place fits i64");
                        return Ok(MapParam::Unit(UnitPlace { unit }));
                    }
                    if resolve.objects.contains(text) {
                        self.no_unit.insert(text.clone());
                    }
                    Ok(MapParam::Lost(LostUnit { lost: text.clone() }))
                }
                _ => Err(refused()),
            }
        });
        let mut params: Vec<MapParam> = params.collect::<Result<_, _>>()?;
        if kind == Self::WAREHOUSE
            && let Some(MapParam::Int(value)) = params.get_mut(1)
        {
            let box_value = NonZeroU64::from(resolve.box_value);
            let boxes = u64::try_from(*value).unwrap_or(0).div_ceil(box_value.get());
            let money = boxes * box_value.get();
            *value = i64::try_from(money).expect("whole boxes of an `i32` value fit i64");
        }
        Ok(CallEntry { kind, params })
    }
}

#[cfg(test)]
mod tests;
