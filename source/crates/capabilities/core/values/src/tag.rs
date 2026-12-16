use serde::{Deserialize, Serialize};

use crate::bits::Bits512;
use crate::name_kind::{Article, NameKind, NameScope, Named};
use crate::names::NameId;

/// A tag, by its place in the match's list of tag names, in the order they were declared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Tag(u16);

impl Tag {
    /// The tag at `index` in the list of names, which is below `LIMIT`.
    pub const fn new(index: u16) -> Self {
        Self(index)
    }

    /// Its place in the list of names.
    pub const fn get(self) -> u16 {
        self.0
    }
}

impl NameId for Tag {
    type Scope = ();
    /// The most tags a match has.
    const LIMIT: usize = Bits512::BITS;

    fn at(index: usize) -> Self {
        Self(u16::try_from(index).expect("tags fit u16"))
    }

    fn index(self) -> usize {
        usize::from(self.0)
    }
}

impl Named for Tag {
    const NAMES: NameKind = NameKind::new("tag", Article::A, NameScope::Match);
}
