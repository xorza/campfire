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
    /// `bevy_ecs` and `src/bundle/remove.rs`, whatever version the registry's directory names, so
    /// an update of the dependency that keeps the file keeps the site.
    CrateFile {
        name: &'static str,
        path: &'static str,
    },
}

impl CallSite {
    /// Whether `file` is the file at `path` of a version of the crate `name`: its last
    /// components are the registry's directory of the crate, `name`, a dash and a version that
    /// starts with a digit, then `path`'s.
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
        let version = directory
            .to_str()
            .and_then(|directory| directory.strip_prefix(name))
            .and_then(|rest| rest.strip_prefix('-'));
        version.is_some_and(|version| version.starts_with(|first: char| first.is_ascii_digit()))
    }
}

#[cfg(test)]
mod tests;
