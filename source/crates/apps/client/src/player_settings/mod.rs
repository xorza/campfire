//! The player's settings of the client's data directory, which the shell's options menu writes
//! and the shell and each match read (12-client.md, The player's settings are a file).

use std::error::Error;
use std::path::Path;

use campfire_client_files::{CameraFile, ClientFile, PlayerSetting, SoundVolumes};
use campfire_common::ErrorReport;
use campfire_host::{ClientDir, ClientLayout};
use campfire_store::{DurableFile, InputFile, PathError, ReadError};
use tracing::error;

use crate::player_settings::error::SettingsWriteError;
use crate::player_settings::settings_file::SettingsFile;

mod error;
pub(crate) mod settings_file;

/// The most bytes a settings file holds: a line of each setting, and room for a hand's edits.
const MOST_BYTES: usize = 4 << 10;

/// The settings of the data directory of `layout`: the mode's own for a directory of none, and,
/// logged, for a file that does not read, so a player's broken file ends no match.
pub(crate) fn read(layout: &ClientLayout) -> SettingsFile {
    let path = layout.settings_file();
    let logged = |problem: &(dyn Error + 'static)| {
        let path = path.display();
        let report = ErrorReport::of(problem);
        error!(%path, error = %report, "the player's settings do not read; the mode's own play");
        SettingsFile::default()
    };
    match InputFile::read(&path, MOST_BYTES) {
        Ok(bytes) => SettingsFile::decode(&bytes).unwrap_or_else(|problem| logged(&problem)),
        Err(PathError {
            error: ReadError::Missing,
            ..
        }) => SettingsFile::default(),
        Err(problem) => logged(&problem),
    }
}

/// The volumes of the mode's own `own`, each of its share of `settings`: the sounds', flat and
/// positional alike, the speech's and the music's.
pub(crate) fn volumes(settings: &SettingsFile, own: SoundVolumes) -> SoundVolumes {
    let sounds = settings.share(PlayerSetting::Sounds);
    SoundVolumes {
        positional: own.positional * sounds,
        flat: own.flat * sounds,
        speech: own.speech * settings.share(PlayerSetting::Speech),
        music: own.music * settings.share(PlayerSetting::Music),
    }
}

/// The camera of the mode's own `own`, its scroll of its share of `settings`.
pub(crate) fn camera(settings: &SettingsFile, own: CameraFile) -> CameraFile {
    CameraFile {
        scroll: own.scroll * settings.share(PlayerSetting::Scroll),
        ..own
    }
}

/// Writes `settings` into the data directory at `data`, which it holds locked as it writes.
pub(crate) fn write(data: &Path, settings: &SettingsFile) -> Result<(), SettingsWriteError> {
    let dir = ClientDir::open(data)?;
    DurableFile::write(&dir.layout().settings_file(), &settings.encode())?;
    Ok(())
}

#[cfg(test)]
mod tests;
