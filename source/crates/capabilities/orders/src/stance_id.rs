use campfire_script::name_script_arg;
use campfire_values::{Article, NameId, NameKind, NameScope, Named};
use serde::{Deserialize, Serialize};

/// A stance of the mode, by its place among the mode's `[stances]` in the order of their names
/// (04-capabilities/control.md, A unit may hold a stance).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StanceId(u8);

impl NameId for StanceId {
    type Scope = ();
    /// The most stances a mode declares.
    const LIMIT: usize = 1 << u8::BITS;

    fn at(index: usize) -> Self {
        Self(u8::try_from(index).expect("stances fit u8"))
    }

    fn index(self) -> usize {
        usize::from(self.0)
    }
}

name_script_arg!(StanceId, |ctx, name| {
    ctx.view().names().table::<StanceId>()?.named(name)
});

impl Named for StanceId {
    const NAMES: NameKind = NameKind::new("stance", Article::A, NameScope::Match);
}
