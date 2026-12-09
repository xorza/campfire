use campfire_common::Tick;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

/// An input's place in its player's chain, counted from 0, and so the count of the inputs before
/// it (05-protocol-spec.md, Chain).
#[must_use]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct InputSeq(u64);

impl InputSeq {
    pub const ZERO: Self = Self(0);
    /// The last seq a reader takes: 2⁶², `Tick::LIMIT`'s, which no session reaches, so the inputs
    /// a file or a session's messages add to a decoded one never pass a `u64`.
    pub const LIMIT: Self = Self(Tick::LIMIT.get());

    pub const fn new(seq: u64) -> Self {
        Self(seq)
    }

    pub const fn get(self) -> u64 {
        self.0
    }

    /// The seq after this one.
    pub const fn next(self) -> Self {
        self.plus(1)
    }

    /// The seq `count` inputs after this one. No session sends enough inputs to pass a `u64`.
    pub const fn plus(self, count: u64) -> Self {
        Self(self.0.checked_add(count).expect("input seqs exhausted"))
    }

    /// The seq `count` inputs before this one; none before the first.
    pub const fn back(self, count: u64) -> Option<Self> {
        match self.0.checked_sub(count) {
            Some(seq) => Some(Self(seq)),
            None => None,
        }
    }

    /// How many inputs after `earlier` this one is; none when it is before it.
    pub const fn since(self, earlier: Self) -> Option<u64> {
        self.0.checked_sub(earlier.0)
    }
}

/// A file or a message is untrusted, so a seq past `InputSeq::LIMIT`, which no session reaches,
/// fails to decode, and no chain, count or ack holds one.
impl<'de> Deserialize<'de> for InputSeq {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let seq = u64::deserialize(deserializer)?;
        if seq > Self::LIMIT.0 {
            return Err(D::Error::custom(
                "an input seq past the last a session makes",
            ));
        }
        Ok(Self(seq))
    }
}

#[cfg(test)]
mod tests {
    use campfire_codec::Binary;

    use super::*;

    #[test]
    fn a_seq_decodes_only_up_to_its_limit_and_counts_on_past_it() {
        // 2⁶² is the last a reader takes: it decodes; one past it and the largest `u64` do not.
        let limit = 1 << 62;
        assert_eq!(InputSeq::LIMIT, InputSeq::new(limit));
        let decoded = |seq: u64| Binary::decode::<InputSeq>(&Binary::encode(&seq)).ok();
        assert_eq!(decoded(limit), Some(InputSeq::LIMIT));
        assert_eq!((decoded(limit + 1), decoded(u64::MAX)), (None, None));
        // A seq writes as its number, and counts on from the limit, as a chain does in memory.
        let seven = InputSeq::new(7);
        assert_eq!(Binary::encode(&seven), Binary::encode(&7_u64));
        assert_eq!((seven.next().get(), seven.plus(3).get()), (8, 10));
        assert_eq!(InputSeq::LIMIT.plus(2).get(), limit + 2);
        assert_eq!(InputSeq::ZERO, InputSeq::default());
        // 10 is 3 inputs after 7, and 7 is none after 8; 7 is 7 after the first, with none 8
        // before it.
        assert_eq!(seven.plus(3).since(seven), Some(3));
        assert_eq!(
            (seven.since(seven), seven.since(seven.next())),
            (Some(0), None)
        );
        assert_eq!((seven.back(7), seven.back(8)), (Some(InputSeq::ZERO), None));
        assert_eq!(seven.plus(3).back(3), Some(seven));
    }
}
