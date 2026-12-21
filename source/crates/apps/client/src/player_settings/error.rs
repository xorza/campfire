use campfire_client_files::PlayerSetting;
use campfire_protocol::RelayUrl;
use campfire_store::{DataDirError, DurableError, PathError};
use thiserror::Error;

/// Why the options menu does not write the player's settings.
#[derive(Debug, Error)]
pub(crate) enum SettingsWriteError {
    #[error("the data directory does not open")]
    Dir(#[from] DataDirError),
    #[error("the settings file is not written")]
    Write(#[from] PathError<DurableError>),
}

/// Why a share of a player's setting is refused.
#[derive(Debug, Clone, PartialEq, Error)]
pub(crate) enum SettingsFileError {
    /// The share is not a number from 0 to the most a share is.
    #[error("the share {share} of `{}` is not a number from 0 to 10", setting.name())]
    Share { setting: PlayerSetting, share: f32 },
    /// The file names this many relays, past the 16 a lobby reads.
    #[error("{0} relays, past the 16 a lobby reads")]
    Relays(usize),
    /// The file names this relay twice.
    #[error("the relay {0} is named twice")]
    RelayTwice(RelayUrl),
}
