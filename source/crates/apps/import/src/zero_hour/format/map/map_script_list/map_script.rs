use std::collections::BTreeMap;

use crate::zero_hour::format::latin_1;
use crate::zero_hour::format::map::chunk_file::ChunkFile;
use crate::zero_hour::format::map::chunk_reader::{ChunkReader, RawChunk};
use crate::zero_hour::format::map::error::{Chunk, MapReadError};
use crate::zero_hour::format::map::map_script_list::script_kind::{CallHeal, CallKind};
use crate::zero_hour::format::map::map_script_list::script_param::{ParamType, ScriptParam};

/// A script, as `Script::ParseScript` reads one: its name, its flags, the seconds between two of
/// its evaluations, 0 for every frame, its conditions, a list of lists any one of which holds when
/// all of its own hold, its actions, and its actions when its conditions do not hold; and the first
/// of its calls of a version that names no kind, which the game matches by its number alone, in
/// the order of its own list of kinds, and none of its lists holds.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MapScript {
    pub(crate) name: String,
    pub(crate) active: bool,
    pub(crate) one_shot: bool,
    pub(crate) easy: bool,
    pub(crate) normal: bool,
    pub(crate) hard: bool,
    pub(crate) subroutine: bool,
    pub(crate) delay_s: u32,
    pub(crate) conditions: Vec<Vec<MapScriptCall>>,
    pub(crate) actions: Vec<MapScriptCall>,
    pub(crate) actions_false: Vec<MapScriptCall>,
    pub(crate) unnamed: Option<UnnamedCall>,
}

/// A condition or an action of a version that names no kind: its chunk and its version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct UnnamedCall {
    pub(crate) chunk: Chunk,
    pub(crate) version: u16,
}

impl From<UnnamedCall> for MapReadError {
    fn from(call: UnnamedCall) -> Self {
        Self::Unnamed(call.chunk, call.version)
    }
}

/// A condition or an action of a script: its kind, by the game's internal name, as
/// `SKIRMISH_BUILD_BUILDING`, and its parameters in order.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MapScriptCall {
    pub(crate) kind: CallKind,
    pub(crate) params: Vec<ScriptParam>,
}

impl MapScriptCall {
    /// The call as its kind takes it now, healed of the count and the types of parameters its
    /// file was saved with as `ScriptAction::ParseAction` and `Condition::ParseCondition` heal
    /// one (`ScriptKind::heals`); a call of a count no heal names stays.
    fn healed(mut self) -> Self {
        let CallKind::Known(kind) = self.kind else {
            return self;
        };
        let value = |kind, int, text: &str| ScriptParam::Value {
            kind,
            int,
            real: 0.0,
            text: text.to_owned(),
        };
        for heal in kind.heals() {
            let count = self.params.len();
            match *heal {
                CallHeal::Append { from, int } if count == from => {
                    let gained = &kind.params()[from..];
                    debug_assert!(!gained.contains(&ParamType::Point), "a heal gains no point");
                    self.params
                        .extend(gained.iter().map(|&gained| value(gained, int, "")));
                }
                CallHeal::ThisPlayerFirst if count == 1 => {
                    let side = value(kind.params()[0], 0, Self::THIS_PLAYER);
                    self.params.insert(0, side);
                }
                CallHeal::Retype { at } => {
                    if let Some(ScriptParam::Value {
                        kind: retyped @ ParamType::Int,
                        ..
                    }) = self.params.get_mut(at)
                    {
                        *retyped = kind.params()[at];
                    }
                }
                CallHeal::Rename { set } if count == 1 => {
                    let flank =
                        matches!(self.params[0], ScriptParam::Value { int, .. } if int != 0);
                    self.params.clear();
                    if flank {
                        self.kind = CallKind::Known(set);
                    }
                }
                CallHeal::Append { .. } | CallHeal::ThisPlayerFirst | CallHeal::Rename { .. } => {}
            }
        }
        self
    }

    /// The side a script's own player is named by (`THIS_PLAYER`).
    pub(crate) const THIS_PLAYER: &str = "<This Player>";
}

impl MapScript {
    /// The script of `chunk`, a `Script` of version 1 or 2, whose names `names` gives.
    pub(super) fn read(
        chunk: RawChunk<'_>,
        names: &BTreeMap<u32, &[u8]>,
    ) -> Result<Self, MapReadError> {
        chunk.check_version(Chunk::Script, 1..=2)?;
        let mut body = chunk.body;
        let name = latin_1::text(body.text()?);
        // Its comment, its conditions' and its actions' comments.
        for _ in 0..3 {
            body.text()?;
        }
        let mut flag = || body.cursor.u8().map(|byte| byte != 0);
        let (active, one_shot) = (flag()?, flag()?);
        let (easy, normal, hard) = (flag()?, flag()?, flag()?);
        let subroutine = flag()?;
        let delay_s = if chunk.version >= 2 {
            body.non_negative()?
        } else {
            0
        };
        let mut script = Self {
            name,
            active,
            one_shot,
            easy,
            normal,
            hard,
            subroutine,
            delay_s,
            conditions: Vec::new(),
            actions: Vec::new(),
            actions_false: Vec::new(),
            unnamed: None,
        };
        while !body.is_empty() {
            let inner = body.chunk()?;
            match ChunkFile::name_of(names, &inner)? {
                b"OrCondition" => {
                    inner.check_version(Chunk::OrCondition, 1..=1)?;
                    let mut all = Vec::new();
                    let mut conditions = inner.body;
                    while !conditions.is_empty() {
                        let condition = conditions.chunk()?;
                        if ChunkFile::name_of(names, &condition)? == b"Condition" {
                            all.extend(script.call(condition, Chunk::Condition, names)?);
                        }
                    }
                    script.conditions.push(all);
                }
                b"ScriptAction" => {
                    let action = script.call(inner, Chunk::ScriptAction, names)?;
                    script.actions.extend(action);
                }
                b"ScriptActionFalse" => {
                    let action = script.call(inner, Chunk::ScriptActionFalse, names)?;
                    script.actions_false.extend(action);
                }
                _ => {}
            }
        }
        Ok(script)
    }

    /// The condition or the action of `chunk`, of `kind`: its type's number, its internal name,
    /// which a `Condition` of version 4 and an action of version 2, the last of each, give and the
    /// game matches its kind by, then its count of parameters and each; none for an older
    /// version, which names none, as Generals' own maps hold, and the script keeps the first such.
    fn call(
        &mut self,
        chunk: RawChunk<'_>,
        kind: Chunk,
        names: &BTreeMap<u32, &[u8]>,
    ) -> Result<Option<MapScriptCall>, MapReadError> {
        let named = match kind {
            Chunk::Condition => 4,
            _ => 2,
        };
        chunk.check_version(kind, 1..=named)?;
        if chunk.version < named {
            let call = UnnamedCall {
                chunk: kind,
                version: chunk.version,
            };
            self.unnamed = self.unnamed.or(Some(call));
            return Ok(None);
        }
        let mut body: ChunkReader<'_> = chunk.body;
        body.cursor.i32()?;
        let key = (body.cursor.i32()? >> 8).cast_unsigned();
        let name = names.get(&key).ok_or(MapReadError::UnknownName(key))?;
        let params = (0..body.count()?)
            .map(|_| ScriptParam::read(&mut body))
            .collect::<Result<_, _>>()?;
        body.ended(kind)?;
        let call = MapScriptCall {
            kind: CallKind::named(&latin_1::text(name)),
            params,
        };
        Ok(Some(call.healed()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_old_files_call_heals_as_the_game_heals_it_and_any_other_call_stays() {
        use ParamType::{AiMood, Boolean, Int, Percent, Real, Side};
        let value = |kind, int, text: &str| ScriptParam::Value {
            kind,
            int,
            real: 0.0,
            text: text.to_owned(),
        };
        let held = |count| vec![value(Int, 7, ""); count];
        let gained =
            |types: &[ParamType], int| types.iter().map(|&of| value(of, int, "")).collect();
        let healed = |count, gains: Vec<ScriptParam>| [held(count), gains].concat();
        // Each kind at a count it was saved with, and the call it heals to: the camera's eases
        // and turn, a team's path's and a speech's flag of 1, a side of no name, a mood's type,
        // a skirmish power's own player first, and a front's defense the flank's of a set flag;
        // nothing at a kind's whole count, at one the game does not heal, or of a kind the import
        // does not name.
        let cases: [(&str, Vec<ScriptParam>, &str, Vec<ScriptParam>); 19] = [
            (
                "MOVE_CAMERA_TO",
                held(3),
                "move_camera_to",
                healed(3, gained(&[Real, Real], 0)),
            ),
            ("MOVE_CAMERA_TO", held(5), "move_camera_to", held(5)),
            ("MOVE_CAMERA_TO", held(2), "move_camera_to", held(2)),
            (
                "PITCH_CAMERA",
                held(2),
                "pitch_camera",
                healed(2, gained(&[Real, Real], 0)),
            ),
            (
                "CAMERA_MOD_SET_FINAL_ZOOM",
                held(1),
                "camera_mod_set_final_zoom",
                healed(1, gained(&[Percent, Percent], 0)),
            ),
            (
                "CAMERA_LOOK_TOWARD_WAYPOINT",
                held(2),
                "camera_look_toward_waypoint",
                healed(2, gained(&[Real, Real, Boolean], 0)),
            ),
            (
                "CAMERA_LOOK_TOWARD_WAYPOINT",
                held(4),
                "camera_look_toward_waypoint",
                healed(4, gained(&[Boolean], 0)),
            ),
            (
                "CAMERA_LOOK_TOWARD_OBJECT",
                held(3),
                "camera_look_toward_object",
                healed(3, gained(&[Real, Real], 0)),
            ),
            (
                "TEAM_FOLLOW_WAYPOINTS",
                held(2),
                "team_follow_waypoints",
                healed(2, gained(&[Boolean], 1)),
            ),
            (
                "SPEECH_PLAY",
                held(1),
                "speech_play",
                healed(1, gained(&[Boolean], 1)),
            ),
            (
                "MAP_SHROUD_AT_WAYPOINT",
                held(2),
                "map_shroud_at_waypoint",
                healed(2, gained(&[Side], 0)),
            ),
            (
                "MAP_REVEAL_ALL_PERM",
                held(0),
                "map_reveal_all_perm",
                gained(&[Side], 0),
            ),
            (
                "TEAM_SET_ATTITUDE",
                held(2),
                "team_set_attitude",
                vec![value(Int, 7, ""), value(AiMood, 7, "")],
            ),
            (
                "SKIRMISH_SPECIAL_POWER_READY",
                held(1),
                "skirmish_special_power_ready",
                [vec![value(Side, 0, "<This Player>")], held(1)].concat(),
            ),
            (
                "SKIRMISH_FIRE_SPECIAL_POWER_AT_MOST_COST",
                held(2),
                "skirmish_fire_special_power_at_most_cost",
                held(2),
            ),
            (
                "SKIRMISH_BUILD_BASE_DEFENSE_FRONT",
                held(1),
                "skirmish_build_base_defense_flank",
                Vec::new(),
            ),
            (
                "SKIRMISH_BUILD_BASE_DEFENSE_FRONT",
                vec![value(Int, 0, "")],
                "skirmish_build_base_defense_front",
                Vec::new(),
            ),
            ("TEAM_HAS_UNITS", held(2), "team_has_units", held(2)),
            ("NO_SUCH_KIND", held(1), "no_such_kind", held(1)),
        ];
        for (kind, params, named, whole) in cases {
            let call = MapScriptCall {
                kind: CallKind::named(kind),
                params,
            };
            let count = call.params.len();
            let healed = call.healed();
            assert_eq!(healed.kind.name(), named, "{kind} of {count}");
            assert_eq!(healed.params, whole, "{kind} of {count}");
        }
        assert_eq!(CallKind::named("NO_SUCH_KIND").known(), None);
    }
}
