//! The shell's files of the mode's package.

use campfire_client_files::ClientFile;
use campfire_package_format::{ContentError, PackageReader};
use campfire_values::PackagePath;

use crate::error::ShellLoadError;

/// The client file of `files` at `path`; none for a file the package lacks.
pub(super) fn read_if_held<T: ClientFile>(
    files: &PackageReader,
    path: &PackagePath,
) -> Result<Option<T>, ShellLoadError> {
    match read(files, path) {
        Ok(file) => Ok(Some(file)),
        Err(ShellLoadError::Read { error, .. })
            if matches!(*error, ContentError::Missing { .. }) =>
        {
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

/// The client file of `files` at `path`.
pub(super) fn read<T: ClientFile>(
    files: &PackageReader,
    path: &PackagePath,
) -> Result<T, ShellLoadError> {
    let bytes = files
        .read_file(path)
        .map_err(|error| ShellLoadError::Read {
            path: path.clone(),
            error: Box::new(error),
        })?;
    T::decode(&bytes).map_err(|error| ShellLoadError::Decode {
        path: path.clone(),
        error: Box::new(error),
    })
}
