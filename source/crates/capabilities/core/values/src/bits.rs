use std::fmt;
use std::iter;
use std::marker::PhantomData;

use serde::de::{Error, SeqAccess, Visitor};
use serde::ser::SerializeTuple;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// `WORDS` words of 64 bits, by index: the storage of the sets of tags, of teams and of other ids
/// of a match, which a rollback copies without an allocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Bits<const WORDS: usize>([u64; WORDS]);

/// 256 bits: a set of teams, of resources, of death kinds or of vision groups.
pub type Bits256 = Bits<4>;

/// 512 bits: a set of tags.
pub type Bits512 = Bits<8>;

impl<const WORDS: usize> Bits<WORDS> {
    pub(crate) const BITS: usize = WORDS * 64;
    pub const NONE: Self = Self([0; WORDS]);
    pub const ALL: Self = Self([u64::MAX; WORDS]);

    /// The bits with bit `index`, below `BITS`, set.
    #[must_use]
    pub const fn with(mut self, index: usize) -> Self {
        self.0[index / 64] |= 1 << (index % 64);
        self
    }

    /// The bits with bit `index`, below `BITS`, clear.
    #[must_use]
    pub const fn without(mut self, index: usize) -> Self {
        self.0[index / 64] &= !(1 << (index % 64));
        self
    }

    pub const fn contains(self, index: usize) -> bool {
        self.0[index / 64] & (1 << (index % 64)) != 0
    }

    /// The bits set in either.
    #[must_use]
    pub(crate) const fn union(mut self, other: Self) -> Self {
        let mut word = 0;
        while word < WORDS {
            self.0[word] |= other.0[word];
            word += 1;
        }
        self
    }

    /// The bits set in both.
    #[must_use]
    pub(crate) const fn common(mut self, other: Self) -> Self {
        let mut word = 0;
        while word < WORDS {
            self.0[word] &= other.0[word];
            word += 1;
        }
        self
    }

    /// Whether the two set a bit in common.
    pub const fn meets(self, other: Self) -> bool {
        let mut word = 0;
        while word < WORDS {
            if self.0[word] & other.0[word] != 0 {
                return true;
            }
            word += 1;
        }
        false
    }

    /// Whether it sets every bit `other` sets.
    pub(crate) const fn covers(self, other: Self) -> bool {
        let mut word = 0;
        while word < WORDS {
            if other.0[word] & !self.0[word] != 0 {
                return false;
            }
            word += 1;
        }
        true
    }

    /// The indices of its set bits, in order.
    pub fn iter(self) -> impl Iterator<Item = usize> {
        self.0.into_iter().enumerate().flat_map(|(word, mut bits)| {
            iter::from_fn(move || {
                let bit = bits.trailing_zeros() as usize;
                bits &= bits.wrapping_sub(1);
                (bit < 64).then_some(word * 64 + bit)
            })
        })
    }
}

impl<const WORDS: usize> Default for Bits<WORDS> {
    fn default() -> Self {
        Self::NONE
    }
}

/// Its words, a tuple of a fixed length, as serde writes an array.
impl<const WORDS: usize> Serialize for Bits<WORDS> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut words = serializer.serialize_tuple(WORDS)?;
        for word in &self.0 {
            words.serialize_element(word)?;
        }
        words.end()
    }
}

impl<'de, const WORDS: usize> Deserialize<'de> for Bits<WORDS> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_tuple(WORDS, WordsVisitor::<WORDS>(PhantomData))
    }
}

/// Reads the words of a `Bits<WORDS>`, exactly `WORDS` of them.
struct WordsVisitor<const WORDS: usize>(PhantomData<[u64; WORDS]>);

impl<'de, const WORDS: usize> Visitor<'de> for WordsVisitor<WORDS> {
    type Value = Bits<WORDS>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{WORDS} words of 64 bits")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut words = [0; WORDS];
        for (at, word) in words.iter_mut().enumerate() {
            *word = seq
                .next_element()?
                .ok_or_else(|| A::Error::invalid_length(at, &self))?;
        }
        if seq.next_element::<u64>()?.is_some() {
            return Err(A::Error::invalid_length(WORDS + 1, &self));
        }
        Ok(Bits(words))
    }
}

#[cfg(test)]
mod tests {
    use campfire_codec::{Binary, Toml};

    use crate::bits::{Bits256, Bits512};

    /// A table of one key, `words`.
    #[derive(Debug, serde::Deserialize)]
    struct Holder<T> {
        words: T,
    }

    #[test]
    fn bits_write_their_words_and_read_back_only_as_many() {
        let bits = Bits512::NONE.with(0).with(511);
        let again: Bits512 = Binary::decode(&Binary::encode(&bits)).unwrap();
        assert_eq!(again, bits);
        assert_eq!(again.iter().collect::<Vec<_>>(), [0, 511]);
        // Four words read as 256 bits, and not as 512.
        let text = "words = [1, 0, 0, 2]";
        let read = Toml::parse::<Holder<Bits256>>(text).unwrap().words;
        assert_eq!(read.iter().collect::<Vec<_>>(), [0, 193]);
        assert!(Toml::parse::<Holder<Bits512>>(text).is_err());
        assert!(Toml::parse::<Holder<Bits256>>("words = [1, 0, 0, 2, 3]").is_err());
    }
}
