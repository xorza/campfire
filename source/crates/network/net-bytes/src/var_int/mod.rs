use thiserror::Error;

/// A variable-length integer of RFC 9000: a value of at most 2^62 - 1, written in network byte
/// order in 1, 2, 4 or 8 bytes, the top two bits of the first byte the base-2 logarithm of the
/// length. A value past its most is no `VarInt`, so a write takes none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VarInt(u64);

/// A value past 2^62 - 1, which no varint holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("a varint holds at most 2^62 - 1")]
pub struct VarIntRange;

impl VarInt {
    pub const MAX: Self = Self((1 << 62) - 1);

    /// `value`, as `From<u32>` gives it, for a constant.
    pub const fn from_u32(value: u32) -> Self {
        Self(value as u64)
    }

    /// The length `len` of a buffer in memory.
    ///
    /// # Panics
    ///
    /// When `len` is past [`MAX`](Self::MAX), which no buffer in memory is.
    pub const fn of_len(len: usize) -> Self {
        // No `usize` is wider than 64 bits, and `u64::try_from` is no const fn.
        let len = len as u64;
        assert!(
            len <= Self::MAX.0,
            "a buffer in memory holds fewer than 2^62 bytes"
        );
        Self(len)
    }

    pub const fn get(self) -> u64 {
        self.0
    }

    /// The bytes its encoding takes, the fewest that hold it.
    pub const fn encoded_len(self) -> usize {
        if self.0 <= 63 {
            1
        } else if self.0 <= 16383 {
            2
        } else if self.0 <= 1_073_741_823 {
            4
        } else {
            8
        }
    }
}

impl From<u16> for VarInt {
    fn from(value: u16) -> Self {
        Self::from_u32(u32::from(value))
    }
}

impl From<u32> for VarInt {
    fn from(value: u32) -> Self {
        Self::from_u32(value)
    }
}

impl TryFrom<u64> for VarInt {
    type Error = VarIntRange;

    fn try_from(value: u64) -> Result<Self, VarIntRange> {
        if value <= Self::MAX.0 {
            Ok(Self(value))
        } else {
            Err(VarIntRange)
        }
    }
}

/// The bytes of the encoding whose first byte is `first`.
pub(crate) const fn encoded_len_of(first: u8) -> usize {
    1 << (first >> 6)
}

#[cfg(test)]
mod tests;
