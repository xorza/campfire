use std::io;
use std::process::ExitStatus;
use std::str::Utf8Error;

use campfire_codec::JsonError;
use campfire_store::{DurableDirError, DurableError, PathError, ReadError};
use thiserror::Error;

/// Why the xtask could not start a command's steps.
#[derive(Debug, Error)]
pub(crate) enum CheckError {
    #[error("cargo did not start to give the workspace's metadata")]
    Metadata(#[source] io::Error),
    #[error("cargo did not give the workspace's metadata: {status}")]
    MetadataFailed { status: ExitStatus },
    #[error("cargo's metadata is not UTF-8")]
    MetadataText(#[source] Utf8Error),
    #[error("cargo's metadata does not read")]
    MetadataJson(#[source] JsonError),
    #[error("the memory available does not read")]
    Memory(#[source] io::Error),
    #[error("rustup did not start to list the toolchain's targets")]
    Rustup(#[source] io::Error),
    #[error("rustup did not list the toolchain's targets: {status}")]
    RustupFailed { status: ExitStatus },
    #[error("rustup's list of targets is not UTF-8")]
    RustupText(#[source] Utf8Error),
}

/// Why a step did not run to its end.
#[derive(Debug, Error)]
pub(crate) enum StepError {
    #[error("its process did not start")]
    Start(#[source] io::Error),
    #[error("its process could not be waited for")]
    Wait(#[source] io::Error),
    #[error("the file it copies does not read")]
    Read(#[source] PathError<ReadError>),
    #[error("the file it copies is not written")]
    Write(#[source] PathError<DurableError>),
    #[error("its directory is not made")]
    Dir(#[source] PathError<DurableDirError>),
}
