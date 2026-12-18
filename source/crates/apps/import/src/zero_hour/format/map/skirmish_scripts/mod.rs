//! The skirmish scripts' file, `Data\Scripts\SkirmishScripts.scb`, which every skirmish map of no
//! scripts of its own plays (`SidesList::prepareForMP_or_Skirmish`).

use std::collections::BTreeMap;

use crate::zero_hour::format::latin_1;
use crate::zero_hour::format::map::chunk_file::ChunkFile;
use crate::zero_hour::format::map::chunk_reader::RawChunk;
use crate::zero_hour::format::map::error::{Chunk, MapReadError};
use crate::zero_hour::format::map::map_dict;
use crate::zero_hour::format::map::map_script_list::MapScriptList;
use crate::zero_hour::format::map::skirmish_scripts::team_template::TeamTemplate;

pub(crate) mod team_template;

/// The skirmish scripts: each side's scripts, by the side's name, as `SkirmishAmerica`, in the
/// file's order, and the teams of every side, each naming its owner.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct SkirmishScripts {
    pub(crate) sides: Vec<ScriptSide>,
    pub(crate) teams: Vec<TeamTemplate>,
}

/// A side's name and its scripts.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ScriptSide {
    pub(crate) name: String,
    pub(crate) scripts: MapScriptList,
}

impl SkirmishScripts {
    /// The file of `bytes`: its `PlayerScriptsList`, its `ScriptsPlayers`, the side of each list in
    /// order, and its `ScriptTeams`; an error for a file of other than one side for each list, or of a
    /// call that names no kind, as the AI runs each by its name.
    pub(crate) fn read(bytes: &[u8]) -> Result<Self, MapReadError> {
        let ChunkFile { names, mut chunks } = ChunkFile::read(bytes)?;
        let mut lists = Vec::new();
        let mut sides = Vec::new();
        let mut teams = Vec::new();
        while !chunks.is_empty() {
            let chunk = chunks.chunk()?;
            match ChunkFile::name_of(&names, &chunk)? {
                b"PlayerScriptsList" => lists = MapScriptList::read_all(chunk, &names)?,
                b"ScriptsPlayers" => sides = Self::sides(chunk, &names)?,
                b"ScriptTeams" => {
                    chunk.check_version(Chunk::ScriptTeams, 1..=1)?;
                    let mut body = chunk.body;
                    while !body.is_empty() {
                        teams.push(TeamTemplate::read(&mut body, &names)?);
                    }
                }
                _ => {}
            }
        }
        let mut scripts = lists.iter().flat_map(|list| {
            let grouped = list.groups.iter().flat_map(|group| &group.scripts);
            list.scripts.iter().chain(grouped)
        });
        if let Some(call) = scripts.find_map(|script| script.unnamed) {
            return Err(call.into());
        }
        if lists.len() != sides.len() {
            return Err(MapReadError::Sides {
                names: sides.len(),
                lists: lists.len(),
            });
        }
        let sides = sides
            .into_iter()
            .zip(lists)
            .map(|(name, scripts)| ScriptSide { name, scripts })
            .collect();
        Ok(Self { sides, teams })
    }

    /// The sides' names of `chunk`, a `ScriptsPlayers` of version 1 or 2, the second giving
    /// whether each name is followed by its side's dictionary, which the import passes over.
    fn sides(
        chunk: RawChunk<'_>,
        names: &BTreeMap<u32, &[u8]>,
    ) -> Result<Vec<String>, MapReadError> {
        chunk.check_version(Chunk::ScriptsPlayers, 1..=2)?;
        let mut body = chunk.body;
        let dicts = chunk.version >= 2 && body.cursor.i32()? != 0;
        let mut sides = Vec::new();
        for _ in 0..body.count()? {
            sides.push(latin_1::text(body.text()?));
            if dicts {
                map_dict::read(&mut body, names, |_, _| {})?;
            }
        }
        body.ended(Chunk::ScriptsPlayers)?;
        Ok(sides)
    }
}

#[cfg(test)]
pub(crate) mod samples;

#[cfg(test)]
mod tests;
