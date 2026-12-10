use std::path::Path;

use crate::os::Native;

/// A link to a file, which a test makes to see that a walk refuses it: a symbolic link on every
/// OS; a named pipe, which a read refuses without waiting; and a socket, which no open opens.
#[derive(Debug)]
pub struct FileLink;

impl FileLink {
    /// Makes `link` a link to the file `target`.
    pub fn make(target: &Path, link: &Path) {
        Native::link_file(target, link).unwrap();
    }

    /// Makes `link` a link to the directory `target`.
    pub fn make_dir(target: &Path, link: &Path) {
        Native::link_dir(target, link).unwrap();
    }

    /// Makes `path` a named pipe, whose open to read waits for a writer unless it waits on none;
    /// false where the OS names no pipe in the file system, as Windows.
    pub fn make_pipe(path: &Path) -> bool {
        Native::make_pipe(path).unwrap()
    }

    /// Makes `path` a socket's file, which the OS opens as no file; false where a test makes
    /// none, as on Windows.
    pub fn make_socket(path: &Path) -> bool {
        Native::make_socket(path).unwrap()
    }
}
