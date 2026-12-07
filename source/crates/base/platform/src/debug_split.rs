use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::os::Native;

/// How a release binary's debug info moves out of it at packaging, into the file its OS's
/// debuggers read beside it (02-engine-core.md, A release keeps its debug info beside its
/// binaries).
#[derive(Debug)]
pub struct DebugSplit;

/// One move of a binary's packaging: what it makes, as a step names it, and how.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitMove {
    pub makes: &'static str,
    pub by: MoveBy,
}

/// How a move of a binary's packaging runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoveBy {
    /// A tool of the OS, by its name on `PATH`, with its arguments.
    Tool {
        program: &'static str,
        args: Vec<OsString>,
    },
    /// A file copied whole.
    Copy { from: PathBuf, to: PathBuf },
}

/// A variable the release build takes, so that its build leaves what the split moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuildVar {
    pub name: &'static str,
    pub value: &'static str,
}

impl DebugSplit {
    /// The variables of the release build that the moves need.
    pub const fn build_vars() -> &'static [BuildVar] {
        Native::DEBUG_BUILD_VARS
    }

    /// The moves that put `built`, the release binary `name`, into `out`, an existing directory,
    /// without its debug info, and that info beside it.
    pub fn moves(name: &str, built: &Path, out: &Path) -> Vec<SplitMove> {
        Native::debug_moves(name, built, out)
    }
}
