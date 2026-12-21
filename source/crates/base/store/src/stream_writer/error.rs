use std::io;
use std::time::Duration;

use thiserror::Error;

/// Why a stream writer stopped, by its step. No write is retried: the bytes of a failed write
/// may be half written, and the stream's order would break.
#[derive(Debug, Error)]
pub enum StreamError {
    #[error("could not write")]
    Write(#[source] io::Error),
    #[error("could not flush what was written")]
    Flush(#[source] io::Error),
    /// The writer's close waited `waited` for the worker to write what the buffer held, and
    /// left it.
    #[error("the close waited {waited:?} for the disk and left bytes unwritten")]
    Unwritten { waited: Duration },
}

/// A stream's kept line refused, as `most` kept lines wait for their write's end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("{most} kept lines wait for their write")]
pub struct KeptFull {
    pub most: usize,
}
