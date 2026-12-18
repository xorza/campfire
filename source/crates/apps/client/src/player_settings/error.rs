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
