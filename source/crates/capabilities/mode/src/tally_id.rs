use campfire_values::{Article, NameId, NameKind, NameScope, Named};

/// A tally of the mode's, by its place in the mode's `[[tallies]]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TallyId(u8);

impl NameId for TallyId {
    type Scope = ();
    const LIMIT: usize = 1 << u8::BITS;

    fn at(index: usize) -> Self {
        Self(u8::try_from(index).expect("tallies fit u8"))
    }

    fn index(self) -> usize {
        usize::from(self.0)
    }
}

impl Named for TallyId {
    const NAMES: NameKind = NameKind::new("tally", Article::A, NameScope::Match);
}
