//! The log's wire helpers: its positions, its lengths, and one value written or read.

use campfire_codec::{Binary, BinaryError};
use serde::{Deserialize, Serialize};

use crate::session_log::error::LogError;

/// A position in the log's buffers, which the file's bound keeps within a `u32`.
pub(super) fn offset(len: usize) -> u32 {
    u32::try_from(len).expect("log positions fit u32")
}

/// The index in the log's buffers of the position `position`, as `offset` gave it.
pub(crate) fn at(position: u32) -> usize {
    usize::try_from(position).expect("a u32 fits usize")
}

pub(super) fn len(len: usize) -> u64 {
    u64::try_from(len).expect("a length fits u64")
}

/// The bytes postcard's varint of `value` takes: 7 bits a byte, at least one.
pub(super) const fn varint_len(value: u64) -> u64 {
    let bits = value.bit_width();
    if bits == 0 {
        1
    } else {
        bits.div_ceil(7) as u64
    }
}

pub(super) fn put<T: Serialize + ?Sized>(out: &mut Vec<u8>, value: &T) {
    Binary::encode_into(value, out);
}

/// Reads one value off the front of `rest`.
pub(super) fn take<'a, T: Deserialize<'a> + Serialize>(rest: &mut &'a [u8]) -> Result<T, LogError> {
    let taken = Binary::take(rest).map_err(|error| match error {
        BinaryError::Truncated => LogError::Truncated,
        BinaryError::NotCanonical => LogError::NotCanonical,
        BinaryError::Malformed(malformed) => LogError::Malformed(malformed),
    })?;
    *rest = taken.rest;
    Ok(taken.value)
}
