use std::io;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::cargo_vars;
use crate::error::CheckError;

/// The targets rustup holds for the workspace's toolchain, the host's among them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct InstalledTargets {
    names: Vec<String>,
}

impl InstalledTargets {
    /// The targets of the toolchain that `source`'s `rust-toolchain.toml` names; none where no
    /// rustup runs, as a toolchain of no rustup holds its host's alone.
    pub(crate) fn query(source: &Path) -> Result<Self, CheckError> {
        let mut rustup = Command::new("rustup");
        rustup
            .args(["target", "list", "--installed"])
            .current_dir(source)
            .stdin(Stdio::null())
            .stderr(Stdio::inherit());
        cargo_vars::remove(&mut rustup);
        let output = match rustup.output() {
            Ok(output) => output,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(CheckError::Rustup(error)),
        };
        if !output.status.success() {
            return Err(CheckError::RustupFailed {
                status: output.status,
            });
        }
        let text = str::from_utf8(&output.stdout).map_err(CheckError::RustupText)?;
        Ok(Self::of_list(text))
    }

    /// The targets of `list`, one a line, as rustup lists them.
    pub(crate) fn of_list(list: &str) -> Self {
        let names = list.lines().map(str::trim).filter(|line| !line.is_empty());
        Self {
            names: names.map(str::to_owned).collect(),
        }
    }

    pub(crate) fn holds(&self, target: &str) -> bool {
        self.names.iter().any(|name| name == target)
    }
}

#[cfg(test)]
mod tests {
    use crate::installed_targets::InstalledTargets;

    #[test]
    fn a_target_is_held_when_its_line_names_it_whole() {
        let installed =
            InstalledTargets::of_list("x86_64-unknown-linux-gnu\nx86_64-pc-windows-gnu\n\n");
        assert!(installed.holds("x86_64-pc-windows-gnu"));
        assert!(installed.holds("x86_64-unknown-linux-gnu"));
        assert!(!installed.holds("x86_64-pc-windows"));
        assert!(!installed.holds(""));
        assert!(!InstalledTargets::default().holds("x86_64-pc-windows-gnu"));
    }
}
