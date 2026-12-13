use serde::{Deserialize, Serialize};

use crate::name_kind::{Article, NameKind, NameScope, Named};
use crate::names::NameId;

/// A kind of death, by its place in the mode's `[combat] death_kinds`: the kind of the damage
/// that killed, the first of a damage that names none (04-capabilities/combat.md, A death has a
/// kind).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DeathKind(u8);

impl DeathKind {
    /// The mode's first death kind, of a damage that names none.
    pub const FIRST: Self = Self(0);
}

impl NameId for DeathKind {
    type Scope = ();
    /// The most death kinds a mode declares: as many as a byte tells apart.
    const LIMIT: usize = 1 << u8::BITS;

    fn at(index: usize) -> Self {
        Self(u8::try_from(index).expect("death kinds fit u8"))
    }

    fn index(self) -> usize {
        usize::from(self.0)
    }
}

impl Named for DeathKind {
    const NAMES: NameKind = NameKind::new("death kind", Article::A, NameScope::Match);
}
