use campfire_common::DeclaredName;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use crate::error::LobbyMenuError;

/// The shell's lobby: its layout, its list of the sessions listed on the player's relays, and its
/// buttons that join the chosen session and go back to the main menu (02-engine-core.md, The lobby is a
/// screen of the shell).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct LobbyMenu {
    fields: LobbyMenuFields,
}

/// What a lobby is made of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LobbyMenuFields {
    pub layout: DeclaredName,
    pub sessions: DeclaredName,
    pub join: DeclaredName,
    pub back: DeclaredName,
}

impl LobbyMenu {
    /// The lobby of `fields`; an error for a window bound twice.
    pub fn new(fields: LobbyMenuFields) -> Result<Self, LobbyMenuError> {
        let windows = [&fields.sessions, &fields.join, &fields.back];
        for (at, window) in windows.iter().enumerate() {
            if windows[..at].contains(window) {
                return Err(LobbyMenuError::WindowTwice((*window).clone()));
            }
        }
        Ok(Self { fields })
    }

    pub const fn fields(&self) -> &LobbyMenuFields {
        &self.fields
    }
}

/// A package's file is untrusted, so a lobby `new` refuses fails to read.
impl<'de> Deserialize<'de> for LobbyMenu {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let fields = LobbyMenuFields::deserialize(deserializer)?;
        Self::new(fields).map_err(D::Error::custom)
    }
}

#[cfg(test)]
mod tests;
