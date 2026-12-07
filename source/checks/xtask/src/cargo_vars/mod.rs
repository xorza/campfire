//! The variables cargo set for the xtask's own run, which no process it starts takes
//! (02-engine-core.md, Cargo's variables stay with the xtask).

use std::env;
use std::ffi::OsStr;
use std::process::Command;

/// Removes from `command` each variable cargo set for the xtask's own run, so a build it starts
/// shares every unit with one started from a shell.
pub(crate) fn remove(command: &mut Command) {
    for (name, _) in env::vars_os().filter(|(name, _)| is_one(name)) {
        command.env_remove(name);
    }
}

/// Whether cargo set the variable `name` for the program `cargo run` runs, as it does for every
/// package.
pub(crate) fn is_one(name: &OsStr) -> bool {
    name.to_str().is_some_and(|name| {
        matches!(name, "CARGO" | "CARGO_MANIFEST_DIR" | "CARGO_MANIFEST_PATH")
            || name.starts_with("CARGO_PKG_")
    })
}

#[cfg(test)]
mod tests;
