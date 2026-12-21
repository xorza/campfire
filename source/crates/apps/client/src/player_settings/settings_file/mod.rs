use campfire_protocol::{PlayerName, RelayUrl};
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use campfire_client_files::{ClientFile, ClientFormat, PlayerSetting};

use crate::player_settings::error::SettingsFileError;

/// The player's settings, the data directory's `settings.toml`, which the options menu writes and
/// the shell and each match read: each setting a share of what the mode's own files give, 1 for
/// theirs, the Nostr relays the lobby reads, and the player's name, when they set one
/// (12-client.md, The player's settings are a file; 12-client.md, A setting is a share of
/// the mode's own; 12-client.md, The relays are the player's settings; 12-client.md, The
/// name is a setting).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct SettingsFile {
    sounds: f32,
    speech: f32,
    music: f32,
    scroll: f32,
    relays: Vec<RelayUrl>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<PlayerName>,
}

impl SettingsFile {
    /// The most a share may be, ten times the mode's own, so a file no menu wrote neither deafens
    /// the player nor throws the camera off the map.
    pub(crate) const MOST_SHARE: f32 = 10.0;

    /// The relays of a file that names none: public relays that Nostr's clients start from.
    pub(crate) const DEFAULT_RELAYS: [&str; 3] = [
        "wss://relay.damus.io",
        "wss://nos.lol",
        "wss://relay.primal.net",
    ];

    /// The most relays a player names: as many as a lobby reads.
    pub(crate) const MOST_RELAYS: usize = 16;

    /// The relays the lobby reads, none of a player who reads none.
    pub(crate) fn relays(&self) -> &[RelayUrl] {
        &self.relays
    }

    /// The player's name, none of a player who set none.
    pub(crate) const fn name(&self) -> Option<&PlayerName> {
        self.name.as_ref()
    }

    /// Sets the player's name, none taking it back.
    pub(crate) fn set_name(&mut self, name: Option<PlayerName>) {
        self.name = name;
    }

    /// `relays`, once they are no more than the most a player names, each named once.
    fn checked_relays(relays: Vec<RelayUrl>) -> Result<Vec<RelayUrl>, SettingsFileError> {
        if relays.len() > Self::MOST_RELAYS {
            return Err(SettingsFileError::Relays(relays.len()));
        }
        for (at, relay) in relays.iter().enumerate() {
            if relays[..at].contains(relay) {
                return Err(SettingsFileError::RelayTwice(relay.clone()));
            }
        }
        Ok(relays)
    }

    /// Its share of `setting`.
    pub(crate) const fn share(&self, setting: PlayerSetting) -> f32 {
        match setting {
            PlayerSetting::Sounds => self.sounds,
            PlayerSetting::Speech => self.speech,
            PlayerSetting::Music => self.music,
            PlayerSetting::Scroll => self.scroll,
        }
    }

    /// Sets its share of `setting` to `share`; an error for one that is not a number from 0 to
    /// `MOST_SHARE`.
    pub(crate) fn set(
        &mut self,
        setting: PlayerSetting,
        share: f32,
    ) -> Result<(), SettingsFileError> {
        if !(0.0..=Self::MOST_SHARE).contains(&share) {
            return Err(SettingsFileError::Share { setting, share });
        }
        *match setting {
            PlayerSetting::Sounds => &mut self.sounds,
            PlayerSetting::Speech => &mut self.speech,
            PlayerSetting::Music => &mut self.music,
            PlayerSetting::Scroll => &mut self.scroll,
        } = share;
        Ok(())
    }
}

/// The mode's own of each setting, and the default relays.
impl Default for SettingsFile {
    fn default() -> Self {
        Self {
            sounds: 1.0,
            speech: 1.0,
            music: 1.0,
            scroll: 1.0,
            relays: (Self::DEFAULT_RELAYS.iter())
                .map(|relay| relay.parse().expect("a default relay is a relay's address"))
                .collect(),
            name: None,
        }
    }
}

/// A player's file is edited by hand, so a share `set` refuses fails to read, as do relays of no
/// relay's address, past the most, or named twice, and a name of no player's name; a setting it
/// lacks is the mode's own, and relays it lacks the default.
impl<'de> Deserialize<'de> for SettingsFile {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fields {
            sounds: Option<f32>,
            speech: Option<f32>,
            music: Option<f32>,
            scroll: Option<f32>,
            relays: Option<Vec<RelayUrl>>,
            name: Option<PlayerName>,
        }
        let Fields {
            sounds,
            speech,
            music,
            scroll,
            relays,
            name,
        } = Fields::deserialize(deserializer)?;
        let mut settings = Self {
            name,
            ..Self::default()
        };
        if let Some(relays) = relays {
            settings.relays = Self::checked_relays(relays).map_err(D::Error::custom)?;
        }
        for (setting, share) in [
            (PlayerSetting::Sounds, sounds),
            (PlayerSetting::Speech, speech),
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
