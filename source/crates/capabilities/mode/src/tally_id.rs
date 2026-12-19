use campfire_script::name_script_arg;
use campfire_values::{Article, NameId, NameKind, NameScope, Named};
use serde::{Deserialize, Serialize};

/// A tally of the mode's, by its place in the mode's `[[tallies]]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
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

name_script_arg!(TallyId, |ctx, name| { ctx.view().names().named(name) });

impl Named for TallyId {
    const NAMES: NameKind = NameKind::new("tally", Article::A, NameScope::Match);
}
