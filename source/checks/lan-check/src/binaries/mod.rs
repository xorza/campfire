use std::env;
use std::path::PathBuf;

use campfire_platform::ExecutableName;

use crate::error::CheckError;

/// The executables the check runs: those beside its own, which `cargo xtask lan` builds with it in
/// one build.
#[derive(Debug)]
pub(crate) struct Binaries {
    pub(crate) server: PathBuf,
    pub(crate) client: PathBuf,
    pub(crate) verifier: PathBuf,
}

impl Binaries {
    /// The server's, client's and verifier's binaries, each its package's name, which the
    /// `lan-build` alias of `.cargo/config.toml` builds with the check: one it left out would be an
    /// old build.
    const NAMES: [&str; 3] = ["campfire-server", "campfire-client", "campfire-verifier"];

    /// The server, client and verifier in the directory of the check's own executable.
    pub(crate) fn beside_check() -> Result<Self, CheckError> {
        let own = env::current_exe().map_err(CheckError::OwnExecutable)?;
        let dir = own.parent().expect("an executable is in a directory");
        let [server, client, verifier] = Self::NAMES.map(|name| dir.join(ExecutableName::of(name)));
        Ok(Self {
            server,
            client,
            verifier,
        })
    }
}

#[cfg(test)]
mod tests;
