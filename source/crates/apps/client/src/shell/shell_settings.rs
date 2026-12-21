use std::path::PathBuf;

use bevy::ecs::resource::Resource;
use campfire_common::ErrorReport;
use tracing::error;

use crate::player_settings;
use crate::player_settings::settings_file::SettingsFile;

/// The player's settings as the shell holds them, read as it opens, and the data directory it
/// writes them into, as its options menu and its lobby change them (12-client.md, The
/// player's settings are a file).
#[derive(Resource, Debug)]
pub(crate) struct ShellSettings {
    pub(crate) file: SettingsFile,
    pub(crate) data: PathBuf,
}

impl ShellSettings {
    /// Writes the settings into the data directory, a failure logged as `what` failing, as the
    /// settings the shell holds still play.
    pub(crate) fn write(&self, what: &str) {
        if let Err(failure) = player_settings::write(&self.data, &self.file) {
            let report = ErrorReport::of(&failure);
            error!(error = %report, "{what} does not write the player's settings");
        }
    }
}
