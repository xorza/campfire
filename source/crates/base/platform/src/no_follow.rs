use std::fs::{File, Metadata};
use std::io;
use std::path::Path;

use crate::os::Native;

/// A file opened to read only when its path's last name is no link: `O_NOFOLLOW` on Unix, as
/// OpenSSH opens a key, and the link itself with `FILE_FLAG_OPEN_REPARSE_POINT` on Windows, whose
/// handle then shows a link. The open waits on no pipe and takes no terminal: `O_NONBLOCK` and
/// `O_NOCTTY` on Unix, which the reads of a regular file ignore, so a pipe at the path opens at
/// once and its handle shows it; Windows names no pipe in the file system, and checks its
/// path's kind before the open, as it opens no directory as a file.
#[derive(Debug)]
pub struct NoFollow;

/// What a no-follow open found at a path: a regular file, open to read, with its handle's own
/// metadata, a link, which it did not follow, or something that is no regular file, as a
/// directory, a pipe or a socket (02-engine-core.md, The no-follow open answers the kind).
#[derive(Debug)]
pub enum NoFollowOpen {
    File { file: File, metadata: Metadata },
    Link,
    NotFile,
}

impl NoFollow {
    /// What is at `path`, a regular file opened; an error for a path of nothing, or one the OS
    /// does not open.
    pub fn open(path: &Path) -> io::Result<NoFollowOpen> {
        Native::open_no_follow(path)
    }
}
