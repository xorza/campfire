use campfire_script::name_script_arg;
use campfire_values::{Article, NameId, NameKind, NameScope, Named};
use serde::{Deserialize, Serialize};

/// A piece of music the mode declares, by its place among the mode's pieces, in the order of their
/// names (03-game-scripting.md, A mode's scripts may set the music).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ModeMusicId(u16);

impl NameId for ModeMusicId {
    type Scope = ();
    const LIMIT: usize = 1 << u16::BITS;

    fn at(index: usize) -> Self {
        Self(u16::try_from(index).expect("pieces of music fit u16"))
    }

    fn index(self) -> usize {
        usize::from(self.0)
    }
}

// A piece of music a script names is one the mode declares, which only the mode's calls name.
name_script_arg!(ModeMusicId, |ctx, name| { ctx.view().names().named(name) });

impl Named for ModeMusicId {
    const NAMES: NameKind = NameKind::new("piece of music", Article::A, NameScope::Match);
}
