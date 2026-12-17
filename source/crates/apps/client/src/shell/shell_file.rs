//! The shell's files of the mode's package.

use campfire_client_files::ClientFile;
use campfire_package_format::PackageReader;
use campfire_values::PackagePath;

use crate::error::ShellLoadError;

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
