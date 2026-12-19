use campfire_common::DeclaredName;
use campfire_values::TextId;
use serde::Serialize;

use crate::zero_hour::map::map_scripts::LostName;

/// What a map's scripts play and show, each by its place, as its first use gives it: the sounds
/// and the speeches, the pieces of music and the labels of the captions, by the game's names
/// (03-game-scripting.md, A mode's sounds are its declared ones).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ScriptCues {
    pub(crate) sounds: Vec<String>,
    pub(crate) music: Vec<String>,
    pub(crate) captions: Vec<String>,
}

/// A map's `ScriptCues` as its data file names them, each what the package made of it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub(crate) struct NamedCues {
    pub(crate) sounds: Vec<MadeOrLost<NamedSound>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) music: Vec<MadeOrLost<NamedMusic>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) captions: Vec<MadeOrLost<NamedCaption>>,
}

/// What the package made of a name of the game's, or a table `{ lost = "<name>" }` of a name it
/// made nothing of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub(crate) enum MadeOrLost<T> {
    Made(T),
    Lost(LostName),
}

/// A sound: the package's, how long it plays, and the caption a speech shows as it starts, its
/// subtitle's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct NamedSound {
    pub(crate) sound: DeclaredName,
    pub(crate) ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) caption: Option<TextId>,
}

/// A piece of music: the package's, and how long it plays through.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct NamedMusic {
    pub(crate) music: DeclaredName,
    pub(crate) ms: u64,
}

/// A caption, its text's message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct NamedCaption {
    pub(crate) caption: TextId,
}
