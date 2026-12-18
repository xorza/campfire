use std::collections::BTreeMap;

use crate::zero_hour::format::latin_1;
use crate::zero_hour::format::map::chunk_file::ChunkFile;
use crate::zero_hour::format::map::chunk_reader::{ChunkReader, RawChunk};
use crate::zero_hour::format::map::error::{Chunk, MapReadError};
use crate::zero_hour::format::map::map_dict;
use crate::zero_hour::format::map::map_script_list::MapScriptList;

/// A side of a map's `SidesList`, as `SidesList::ParseSidesDataChunk` reads one: its player's
/// name, empty for the neutral side, its faction's, its player template's name, and its scripts,
/// none for a side the file gives no list of.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct MapSide {
    pub(crate) name: String,
    pub(crate) faction: String,
    pub(crate) scripts: MapScriptList,
}

impl MapSide {
    /// The most sides a map holds (`MAX_PLAYER_COUNT`), past which the game stops its read in
    /// the middle of the chunk.
    const MOST: usize = 16;

    /// The sides of `chunk`, a `SidesList` of version 1 to 3, whose names `names` gives, each with
    /// the list of its place in the chunk's `PlayerScriptsList`, a list past the sides dropped as
    /// the game drops it; an error for more sides than the game reads.
    pub(crate) fn read_all(
        chunk: RawChunk<'_>,
        names: &BTreeMap<u32, &[u8]>,
    ) -> Result<Vec<Self>, MapReadError> {
        chunk.check_version(Chunk::SidesList, 1..=3)?;
        let mut body = chunk.body;
        let count = body.count()?;
        if count > Self::MOST {
            return Err(MapReadError::SideCount(count));
        }
        let mut sides = Vec::with_capacity(count);
        for _ in 0..count {
            let mut side = Self::default();
            map_dict::read(&mut body, names, |key, value| {
                let text = value.text().map(latin_1::text);
                match key {
                    b"playerName" => side.name = text.unwrap_or_default(),
                    b"playerFaction" => side.faction = text.unwrap_or_default(),
                    _ => {}
                }
            })?;
            Self::skip_build_list(&mut body, chunk.version)?;
            sides.push(side);
        }
        if chunk.version >= 2 {
            for _ in 0..body.count()? {
                map_dict::read(&mut body, names, |_, _| {})?;
            }
        }
        while !body.is_empty() {
            let inner = body.chunk()?;
            if ChunkFile::name_of(names, &inner)? != b"PlayerScriptsList" {
                continue;
            }
            let lists = MapScriptList::read_all(inner, names)?;
            for (side, scripts) in sides.iter_mut().zip(lists) {
                side.scripts = scripts;
            }
        }
        Ok(sides)
    }

    /// Passes over a side's build list, of a chunk of `version`.
    fn skip_build_list(body: &mut ChunkReader<'_>, version: u16) -> Result<(), MapReadError> {
        for _ in 0..body.count()? {
            // Its building's name, its template's, its point, its angle, whether it is initially
            // built, and its rebuilds.
            body.text()?;
            body.text()?;
            body.cursor.take(4 * 4 + 1 + 4)?;
            if version >= 3 {
                // Its script, its health, and whether it whines, is unsellable and repairable.
                body.text()?;
                body.cursor.take(4 + 3)?;
            }
        }
        Ok(())
    }
}
