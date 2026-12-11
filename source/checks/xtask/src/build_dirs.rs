use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use campfire_codec::{Json, JsonError};
use serde::Deserialize;

use crate::cargo_vars;
use crate::error::CheckError;

/// Where the workspace's sources and its builds sit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BuildDirs {
    /// The workspace's root, `source/`, where each step runs.
    pub(crate) source: PathBuf,
    /// Cargo's target directory, absolute, as cargo resolves it for the caller: from a variable,
    /// a configuration's `build.target-dir` or its default, `target` in the workspace.
    pub(crate) target: PathBuf,
}

/// What `cargo metadata` says of the workspace: its target directory, and each package's name
/// and its targets' kinds.
#[derive(Debug, Deserialize)]
struct CargoMetadata {
    target_directory: PathBuf,
    #[serde(default)]
    packages: Vec<MetadataPackage>,
}

/// A package of `cargo metadata`, by its name and its targets.
#[derive(Debug, Deserialize)]
struct MetadataPackage {
    name: String,
    targets: Vec<MetadataTarget>,
}

/// A target of a package, by its kinds, as `bench`.
#[derive(Debug, Deserialize)]
struct MetadataTarget {
    kind: Vec<String>,
}

impl BuildDirs {
    /// The workspace this xtask was built in, and the target directory cargo gives it, asked in
    /// the caller's directory, where cargo resolved the xtask's own build's (02-engine-core.md,
    /// Cargo's variables stay with the xtask).
    pub(crate) fn of_workspace() -> Result<Self, CheckError> {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
        let source = manifest
            .parent()
            .and_then(Path::parent)
            .expect("the xtask's crate sits in `source/checks/`")
            .to_owned();
        let text = Self::metadata(&source)?;
        let target = Self::target_of(&text).map_err(CheckError::MetadataJson)?;
        Ok(Self { source, target })
    }

    /// The workspace's crates with a `[[bench]]`, sorted, as `cargo metadata` lists them: the
    /// crates a run of the benches builds, each with its own features (02-engine-core.md, One
    /// selection for every run).
    pub(crate) fn benched(&self) -> Result<Vec<String>, CheckError> {
        let text = Self::metadata(&self.source)?;
        Self::benched_of(&text).map_err(CheckError::MetadataJson)
    }

    /// The JSON `cargo metadata` prints of the workspace at `source`, of its own packages alone.
    fn metadata(source: &Path) -> Result<String, CheckError> {
        let mut cargo = Command::new("cargo");
        cargo
            .args([
                "metadata",
                "--format-version",
                "1",
                "--no-deps",
                "--manifest-path",
            ])
            .arg(source.join("Cargo.toml"))
            .stdin(Stdio::null())
            .stderr(Stdio::inherit());
        cargo_vars::remove(&mut cargo);
        let output = cargo.output().map_err(CheckError::Metadata)?;
        if !output.status.success() {
            return Err(CheckError::MetadataFailed {
                status: output.status,
            });
        }
        let text = str::from_utf8(&output.stdout).map_err(CheckError::MetadataText)?;
        Ok(text.to_owned())
    }

    /// The target directory of `metadata`, the JSON `cargo metadata` prints.
    fn target_of(metadata: &str) -> Result<PathBuf, JsonError> {
        let metadata: CargoMetadata = Json::parse(metadata)?;
        Ok(metadata.target_directory)
    }

    /// The packages of `metadata` with a target of the kind `bench`, sorted by name.
    fn benched_of(metadata: &str) -> Result<Vec<String>, JsonError> {
        let metadata: CargoMetadata = Json::parse(metadata)?;
        let mut names: Vec<String> = (metadata.packages.into_iter())
            .filter(|package| {
                (package.targets.iter())
                    .any(|target| target.kind.iter().any(|kind| kind == "bench"))
            })
            .map(|package| package.name)
            .collect();
        names.sort_unstable();
        Ok(names)
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use crate::build_dirs::BuildDirs;

    #[test]
    fn the_target_directory_is_the_one_cargo_metadata_gives() {
        let metadata = r#"{"packages":[],"target_directory":"/t/target","workspace_root":"/w"}"#;
        assert_eq!(
            BuildDirs::target_of(metadata).unwrap(),
            Path::new("/t/target")
        );
        assert!(BuildDirs::target_of(r#"{"packages":[]}"#).is_err());
        // The packages of a bench target, by name, whatever other targets they hold.
        let packages = r#"{"target_directory":"/t","packages":[
            {"name":"z","targets":[{"kind":["lib"]},{"kind":["bench"]}]},
            {"name":"lib","targets":[{"kind":["lib"]},{"kind":["test"]}]},
            {"name":"a","targets":[{"kind":["bench"]}]}]}"#;
        assert_eq!(BuildDirs::benched_of(packages).unwrap(), ["a", "z"]);
        // The workspace's own: the xtask's crate sits two directories under it, and cargo gives
        // every target directory absolute.
        let dirs = BuildDirs::of_workspace().unwrap();
        assert!(dirs.source.is_absolute());
        assert_eq!(dirs.source.file_name().unwrap(), "source");
        assert!(dirs.target.is_absolute(), "{}", dirs.target.display());
        let benched = dirs.benched().unwrap();
        assert!(
            benched.iter().any(|name| name == "campfire-sim"),
            "{benched:?}"
        );
    }
}
