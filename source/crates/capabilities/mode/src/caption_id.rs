use campfire_script::name_script_arg;
use campfire_values::{Article, NameId, NameKind, NameScope, Named};
use serde::{Deserialize, Serialize};

/// A caption the mode declares, a message of its package's text, by its place among the mode's
/// captions, in the order of their names (03-game-scripting.md, A caption is the match's).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CaptionId(u16);

impl NameId for CaptionId {
    type Scope = ();
    const LIMIT: usize = 1 << u16::BITS;

    fn at(index: usize) -> Self {
        Self(u16::try_from(index).expect("captions fit u16"))
    }

    fn index(self) -> usize {
        usize::from(self.0)
    }
}

// A caption a script names is one the mode declares, which only the mode's calls name.
name_script_arg!(CaptionId, |ctx, name| { ctx.view().names().named(name) });

impl Named for CaptionId {
    const NAMES: NameKind = NameKind::new("caption", Article::A, NameScope::Match);
}
