use std::ffi::OsStr;
use std::path::{Component, Path};

/// Where an allocation's call stack passes: a function a dependency compiled whole keeps its
/// whole name, as `bevy_replicon::client::receive_replication`, while one inlined into the
/// workspace's code keeps only its short name and its source file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallSite {
    /// A part of the function's name.
    Function(&'static str),
    /// The end of a source file's path in the workspace, in whole components, as
    /// `net-channels/src/channels/send_side.rs`.
    File(&'static str),
    /// A source file of a dependency: its crate's name and its path inside the crate, as
    /// `bevy_ecs` and `src/bundle/remove.rs`, whatever version the registry's directory names, or
    /// whatever commit a git dependency's checkout holds, so an update of the dependency that
    /// keeps the file keeps the site.
    CrateFile {
        name: &'static str,
        path: &'static str,
    },
}

impl CallSite {
    /// Whether `file` is the file at `path` of a version of the crate `name`: its last
    /// components are the registry's directory of the crate, `name`, a dash and a version that
    /// starts with a digit, or Cargo's checkout of a git dependency, `checkouts`, the repository's
    /// `name`, a dash and a hash in hex, and the commit's in hex, then `path`'s.
    pub(crate) fn lies_in(file: &Path, name: &str, path: &str) -> bool {
        let mut components = file.components().rev();
        let inside = Path::new(path).components().rev();
        for part in inside {
            if components.next() != Some(part) {
                return false;
            }
        }
        let Some(Component::Normal(directory)) = components.next() else {
            return false;
        };
        let hex =
            |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_hexdigit());
        if name_suffix(directory, name)
            .is_some_and(|version| version.starts_with(|first: char| first.is_ascii_digit()))
        {
            return true;
        }
        let commit = directory.to_str().is_some_and(hex);
        let repository = components.next().and_then(|component| match component {
            Component::Normal(repository) => name_suffix(repository, name),
            _ => None,
        });
        commit
            && repository.is_some_and(hex)
            && components.next() == Some(Component::Normal(OsStr::new("checkouts")))
    }
}

/// What of `directory` follows the crate's `name` and a dash, when it starts so.
fn name_suffix<'a>(directory: &'a OsStr, name: &str) -> Option<&'a str> {
    directory.to_str()?.strip_prefix(name)?.strip_prefix('-')
}

#[cfg(test)]
mod tests;
