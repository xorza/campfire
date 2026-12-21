//! A side's scripts, as a map's `SidesList` and the skirmish scripts' file hold them in a
//! `PlayerScriptsList` (`ScriptList::ParseScriptsDataChunk`).

use std::collections::BTreeMap;

use crate::zero_hour::format::latin_1;
use crate::zero_hour::format::map::chunk_file::ChunkFile;
use crate::zero_hour::format::map::chunk_reader::RawChunk;
use crate::zero_hour::format::map::error::{Chunk, MapReadError};
use crate::zero_hour::format::map::map_script_list::map_script::{MapScript, MapScriptCall};

pub(crate) mod map_script;
pub(crate) mod script_kind;
pub(crate) mod script_param;

/// A side's scripts: those outside a group, then its groups, each in the file's order, as
/// `ScriptEngine` runs a side's own scripts before its groups'.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct MapScriptList {
    pub(crate) scripts: Vec<MapScript>,
    pub(crate) groups: Vec<ScriptGroup>,
}

/// A group of scripts: its name, whether it is active, whether it is a subroutine, and its
/// scripts, as `ScriptGroup::ParseGroupDataChunk` reads one.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ScriptGroup {
    pub(crate) name: String,
    pub(crate) active: bool,
    pub(crate) subroutine: bool,
    pub(crate) scripts: Vec<MapScript>,
}

impl MapScriptList {
    /// Each condition and each action of its scripts, those of a false result among them.
    pub(crate) fn calls(&self) -> impl Iterator<Item = &MapScriptCall> {
        let grouped = self.groups.iter().flat_map(|group| &group.scripts);
        self.scripts.iter().chain(grouped).flat_map(|script| {
            let conditions = script.conditions.iter().flatten();
            (conditions.chain(&script.actions)).chain(&script.actions_false)
        })
    }

    /// The lists of `chunk`, a `PlayerScriptsList`, one for each side in order, whose names
    /// `names` gives; a chunk of another name inside is passed over, as the game's parser passes
    /// over a chunk it has no parser for.
    pub(crate) fn read_all(
        chunk: RawChunk<'_>,
        names: &BTreeMap<u32, &[u8]>,
    ) -> Result<Vec<Self>, MapReadError> {
        // The game writes its version as the enumerator after the conditions' last, which grew
        // with their versions, and reads any (`ScriptList::ParseScriptsDataChunk`).
        let mut lists = Vec::new();
        let mut body = chunk.body;
        while !body.is_empty() {
            let list = body.chunk()?;
            if ChunkFile::name_of(names, &list)? == b"ScriptList" {
                lists.push(Self::read(list, names)?);
            }
        }
        Ok(lists)
    }

    /// The list of `chunk`, a `ScriptList` chunk.
    fn read(chunk: RawChunk<'_>, names: &BTreeMap<u32, &[u8]>) -> Result<Self, MapReadError> {
        chunk.check_version(Chunk::ScriptList, 1..=1)?;
        let mut list = Self::default();
        let mut body = chunk.body;
        while !body.is_empty() {
            let inner = body.chunk()?;
            match ChunkFile::name_of(names, &inner)? {
                b"Script" => list.scripts.push(MapScript::read(inner, names)?),
                b"ScriptGroup" => list.groups.push(ScriptGroup::read(inner, names)?),
                _ => {}
            }
        }
        Ok(list)
    }
}

impl ScriptGroup {
    /// The group of `chunk`, a `ScriptGroup` of version 1 or 2, the second giving whether it is
    /// a subroutine.
    fn read(chunk: RawChunk<'_>, names: &BTreeMap<u32, &[u8]>) -> Result<Self, MapReadError> {
        chunk.check_version(Chunk::ScriptGroup, 1..=2)?;
        let mut body = chunk.body;
        let name = latin_1::text(body.text()?);
        let active = body.cursor.u8()? != 0;
        let subroutine = chunk.version >= 2 && body.cursor.u8()? != 0;
        let mut scripts = Vec::new();
        while !body.is_empty() {
            let inner = body.chunk()?;
            if ChunkFile::name_of(names, &inner)? == b"Script" {
                scripts.push(MapScript::read(inner, names)?);
            }
        }
        Ok(Self {
            name,
            active,
            subroutine,
            scripts,
        })
    }
}
