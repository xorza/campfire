use campfire_store::{PathError, ReadError};
use thiserror::Error;

use crate::error::ReportWriteError;
use crate::server::session_dir::error::SessionPublishError;

/// Why a report's log was not written into its folder, by its step.
#[derive(Debug, Error)]
pub(crate) enum ReportPublishError {
    #[error(transparent)]
    Folder(#[from] ReportWriteError),
    /// The live log so far did not publish from the journal.
    #[error(transparent)]
    Journal(#[from] SessionPublishError),
    /// The published log a replay replays did not open to read.
    #[error(transparent)]
    Replayed(#[from] PathError<ReadError>),
}
