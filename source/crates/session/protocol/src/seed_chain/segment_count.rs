use std::num::NonZeroU32;

use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

/// How many segments a session may have, the length of its seed chain: 1 to `MAX`, so a reader
/// bounds the seeds a chain or a log's segments take before it hashes or holds any.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct SegmentCount(NonZeroU32);

impl SegmentCount {
    pub const MIN: Self = Self(NonZeroU32::MIN);
    /// The most segments a session has.
    pub const MAX: Self = Self(NonZeroU32::new(1024).unwrap());

    /// A count of `len` segments; none for no segment, or past `MAX`.
    pub const fn new(len: u32) -> Option<Self> {
        match NonZeroU32::new(len) {
            Some(len) if len.get() <= Self::MAX.get() => Some(Self(len)),
            _ => None,
        }
    }

    pub const fn get(self) -> u32 {
        self.0.get()
    }
}

/// A file is untrusted, so a count of no segment, or past `SegmentCount::MAX`, fails to decode,
/// and no chain is as long as a corrupt length says.
impl<'de> Deserialize<'de> for SegmentCount {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let len = u32::deserialize(deserializer)?;
        Self::new(len).ok_or_else(|| D::Error::custom("a session of 1 to 1,024 segments"))
    }
}
