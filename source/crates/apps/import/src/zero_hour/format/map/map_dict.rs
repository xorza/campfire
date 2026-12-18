//! A map's dictionary, as `DataChunkInput::readDict` reads it: a count, then each key, named by
//! the map's table, with its type, and its value.

use std::collections::BTreeMap;

use crate::zero_hour::format::map::chunk_reader::ChunkReader;
use crate::zero_hour::format::map::error::MapReadError;

/// A dictionary value the import reads, or a text of UTF-16 it skips.
#[derive(Debug, Clone, Copy)]
pub(crate) enum DictValue<'a> {
    Bool(bool),
    Int(i32),
    Real(f32),
    Text(&'a [u8]),
    Other,
}

impl<'a> DictValue<'a> {
    /// Its text, none for a value of another type, as the game's `Dict::getAsciiString` reads one.
    pub(crate) const fn text(self) -> Option<&'a [u8]> {
        match self {
            Self::Text(text) => Some(text),
            Self::Bool(_) | Self::Int(_) | Self::Real(_) | Self::Other => None,
        }
    }
}

/// Reads the dictionary at the front of `body`, its keys named by `names`, and calls `entry` with
/// each key and its value, in the order the map gives them, so a key set twice ends at its last.
pub(crate) fn read<'a>(
    body: &mut ChunkReader<'a>,
    names: &BTreeMap<u32, &[u8]>,
    mut entry: impl FnMut(&[u8], DictValue<'a>),
) -> Result<(), MapReadError> {
    for _ in 0..body.cursor.u16()? {
        let key_and_type = body.cursor.i32()?;
        let key_id = (key_and_type >> 8).cast_unsigned();
        let key = *names
            .get(&key_id)
            .ok_or(MapReadError::UnknownName(key_id))?;
        let value = match key_and_type.to_le_bytes()[0] {
            0 => DictValue::Bool(body.cursor.u8()? != 0),
            1 => DictValue::Int(body.cursor.i32()?),
            2 => DictValue::Real(body.cursor.f32()?),
            3 => DictValue::Text(body.text()?),
            4 => {
                let len = body.cursor.u16()?;
                body.cursor
                    .take(usize::from(len) * 2)
                    .map(|_| DictValue::Other)?
            }
            other => return Err(MapReadError::DictType(other)),
        };
        entry(key, value);
    }
    Ok(())
}
