use std::collections::BTreeMap;

use crate::zero_hour::format::latin_1;
use crate::zero_hour::format::map::chunk_file::ChunkFile;
use crate::zero_hour::format::map::chunk_reader::{ChunkReader, RawChunk};
use crate::zero_hour::format::map::error::{Chunk, MapReadError};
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

/// A condition or an action of a script: its kind, the game's internal name, as
/// `SKIRMISH_BUILD_BUILDING`, and its parameters in order.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MapScriptCall {
    pub(crate) kind: String,
    pub(crate) params: Vec<ScriptParam>,
}

impl MapScriptCall {
    /// The call with the parameters that its kind gained since its map was saved, each 0, as
    /// `ScriptAction::ReadActionDataChunk` heals an action of the camera's of an old file: the
    /// eases of its time, and whether a turn goes the other way round.
    fn completed(mut self) -> Self {
        use ParamType::{Boolean, Percent, Real};
        let gained: &[ParamType] = match (self.kind.as_str(), self.params.len()) {
            ("CAMERA_MOD_SET_FINAL_ZOOM" | "CAMERA_MOD_SET_FINAL_PITCH", 1) => &[Percent, Percent],
            (
                "MOVE_CAMERA_TO" | "MOVE_CAMERA_ALONG_WAYPOINT_PATH" | "CAMERA_LOOK_TOWARD_OBJECT",
                3,
            )
            | ("RESET_CAMERA" | "ZOOM_CAMERA" | "PITCH_CAMERA" | "ROTATE_CAMERA", 2) => {
                &[Real, Real]
            }
            ("CAMERA_LOOK_TOWARD_WAYPOINT", 2) => &[Real, Real, Boolean],
            ("CAMERA_LOOK_TOWARD_WAYPOINT", 4) => &[Boolean],
            _ => &[],
        };
        self.params
            .extend(gained.iter().map(|&kind| ScriptParam::Value {
                kind,
                int: 0,
                real: 0.0,
                text: String::new(),
            }));
        self
    }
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
            kind: latin_1::text(name),
            params,
        };
        Ok(Some(call.completed()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_old_files_camera_action_gains_its_eases_and_any_other_call_stays() {
        use ParamType::{Boolean, Int, Percent, Real};
        // Each kind at each count it was saved with, and what it gains: nothing at its whole count,
        // or at one the game does not heal.
        let cases: [(&str, usize, &[ParamType]); 9] = [
            ("MOVE_CAMERA_TO", 3, &[Real, Real]),
            ("MOVE_CAMERA_TO", 5, &[]),
            ("MOVE_CAMERA_TO", 2, &[]),
            ("PITCH_CAMERA", 2, &[Real, Real]),
            ("CAMERA_MOD_SET_FINAL_ZOOM", 1, &[Percent, Percent]),
            ("CAMERA_LOOK_TOWARD_WAYPOINT", 2, &[Real, Real, Boolean]),
            ("CAMERA_LOOK_TOWARD_WAYPOINT", 4, &[Boolean]),
            ("CAMERA_LOOK_TOWARD_OBJECT", 3, &[Real, Real]),
            ("SET_TIMER", 2, &[]),
        ];
        let value = |kind, int| ScriptParam::Value {
            kind,
            int,
            real: 0.0,
            text: String::new(),
        };
        for (kind, count, gained) in cases {
            let held = vec![value(Int, 7); count];
            let call = MapScriptCall {
                kind: kind.to_owned(),
                params: held.clone(),
            };
            let whole = [held, gained.iter().map(|&of| value(of, 0)).collect()].concat();
            assert_eq!(call.completed().params, whole, "{kind} of {count}");
        }
    }
}
