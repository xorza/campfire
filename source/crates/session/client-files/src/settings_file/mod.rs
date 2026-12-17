use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use crate::client_file::{ClientFile, ClientFormat};
use crate::error::SettingsFileError;
use crate::player_setting::PlayerSetting;

/// The player's settings, the data directory's `settings.toml`, which the options menu writes
/// and the shell and each match read: each setting a share of what the mode's own files give, 1
/// for theirs (02-engine-core.md, The player's settings are a file; 02-engine-core.md, A setting is
/// a share of the mode's own).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct SettingsFile {
    sounds: f32,
    music: f32,
    scroll: f32,
}

impl SettingsFile {
    /// The most a share may be, ten times the mode's own, so a file no menu wrote neither deafens
    /// the player nor throws the camera off the map.
    pub const MOST_SHARE: f32 = 10.0;

    /// Its share of `setting`.
    pub const fn share(&self, setting: PlayerSetting) -> f32 {
        match setting {
            PlayerSetting::Sounds => self.sounds,
            PlayerSetting::Music => self.music,
            PlayerSetting::Scroll => self.scroll,
        }
    }

    /// Sets its share of `setting` to `share`; an error for one that is not a number from 0 to
    /// `MOST_SHARE`.
    pub fn set(&mut self, setting: PlayerSetting, share: f32) -> Result<(), SettingsFileError> {
        if !(0.0..=Self::MOST_SHARE).contains(&share) {
            return Err(SettingsFileError::Share { setting, share });
        }
        *match setting {
            PlayerSetting::Sounds => &mut self.sounds,
            PlayerSetting::Music => &mut self.music,
            PlayerSetting::Scroll => &mut self.scroll,
        } = share;
        Ok(())
    }
}

/// The mode's own of each setting.
impl Default for SettingsFile {
    fn default() -> Self {
        Self {
            sounds: 1.0,
            music: 1.0,
            scroll: 1.0,
        }
    }
}

/// A player's file is edited by hand, so a share `set` refuses fails to read, and a setting it
/// lacks is the mode's own.
impl<'de> Deserialize<'de> for SettingsFile {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fields {
            sounds: Option<f32>,
            music: Option<f32>,
            scroll: Option<f32>,
        }
        let Fields {
            sounds,
            music,
            scroll,
        } = Fields::deserialize(deserializer)?;
        let mut settings = Self::default();
        for (setting, share) in [
            (PlayerSetting::Sounds, sounds),
            (PlayerSetting::Music, music),
            (PlayerSetting::Scroll, scroll),
        ] {
            if let Some(share) = share {
                settings.set(setting, share).map_err(D::Error::custom)?;
            }
        }
        Ok(settings)
    }
}

impl ClientFile for SettingsFile {
    const FORMAT: ClientFormat = ClientFormat::Toml;
}

#[cfg(test)]
mod tests;
