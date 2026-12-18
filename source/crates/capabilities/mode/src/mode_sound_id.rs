use campfire_script::name_script_arg;
use campfire_values::{Article, NameId, NameKind, NameScope, Named};
use serde::{Deserialize, Serialize};

/// A sound the mode declares, by its place among the mode's sounds, in the order of their names
/// (03-game-scripting.md, A mode's sounds are its declared ones).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ModeSoundId(u16);

impl NameId for ModeSoundId {
    type Scope = ();
    const LIMIT: usize = 1 << u16::BITS;

    fn at(index: usize) -> Self {
        Self(u16::try_from(index).expect("sounds fit u16"))
    }

    fn index(self) -> usize {
        usize::from(self.0)
    }
}

// A sound a script names is one the mode declares, which only the mode's calls name.
name_script_arg!(ModeSoundId, |ctx, name| { ctx.view().names().named(name) });

impl Named for ModeSoundId {
    const NAMES: NameKind = NameKind::new("sound", Article::A, NameScope::Match);
}
