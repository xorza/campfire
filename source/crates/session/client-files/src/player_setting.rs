use serde::{Deserialize, Serialize};

/// A setting of the player's, of the data directory's settings file: the volume of the sounds,
/// those that play at a place and those that play flat alike, the speech's, the music's, and the
/// camera's scroll's speed (02-engine-core.md, A setting is a share of the mode's own).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayerSetting {
    Sounds,
    Speech,
    Music,
    Scroll,
}

impl PlayerSetting {
    /// Its name in the settings file and the shell file.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Sounds => "sounds",
            Self::Speech => "speech",
            Self::Music => "music",
            Self::Scroll => "scroll",
        }
    }
}
