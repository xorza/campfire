use std::collections::BTreeMap;

use crate::zero_hour::format::map::chunk_reader::{ChunkReader, RawChunk};
use crate::zero_hour::format::map::error::MapReadError;

/// A chunk file of the game, a map or a scripts file, as `DataChunkInput` reads one: the table of
/// its chunks' and its keys' names by id, after its `CkMp` tag, and its chunks.
#[derive(Debug)]
pub(crate) struct ChunkFile<'a> {
    pub(crate) names: BTreeMap<u32, &'a [u8]>,
    pub(crate) chunks: ChunkReader<'a>,
}

impl<'a> ChunkFile<'a> {
    /// The file of `bytes`, unpacked; refused when it does not start with `CkMp`, or its table
    /// names an id twice or ends early.
    pub(crate) fn read(bytes: &'a [u8]) -> Result<Self, MapReadError> {
        let mut chunks = ChunkReader::new(bytes);
        if chunks.cursor.take(4) != Ok(b"CkMp") {
            return Err(MapReadError::NotChunks);
        }
        let mut names = BTreeMap::new();
        for _ in 0..chunks.count()? {
            let len = chunks.cursor.u8()?;
            let name = chunks.cursor.take(len.into())?;
            let id = chunks.cursor.u32()?;
            if names.insert(id, name).is_some() {
                return Err(MapReadError::NameTwice(id));
            }
        }
        Ok(Self { names, chunks })
    }

    /// The name of `chunk`, as the table gives it.
    pub(crate) fn name_of(
        names: &BTreeMap<u32, &'a [u8]>,
        chunk: &RawChunk<'_>,
    ) -> Result<&'a [u8], MapReadError> {
        names
            .get(&chunk.id)
            .copied()
            .ok_or(MapReadError::UnknownName(chunk.id))
    }
}
