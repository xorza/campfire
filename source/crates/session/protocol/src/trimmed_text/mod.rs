use std::fmt;

use serde::{Deserialize, Serialize};

use crate::main_key::MainKey;
use crate::nsec::bech32;
use crate::trimmed_text::error::TrimmedTextError;

pub(crate) mod error;

/// A short text a person wrote, which another shows on one line: its whitespace at both ends
/// trimmed, of one character at the least and `MOST_CHARS` at the most, none a control
/// character, which would break the line. Checked as it is made and as it is read, so a peer's
/// message holds no other.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct TrimmedText<const MOST_CHARS: usize>(Box<str>);

/// A line of chat: past any game's entry field, Zero Hour's 128 among them, so the protocol cuts
/// no line a client lets its player type, and a bound on what one line costs a relay.
pub type ChatText = TrimmedText<255>;

/// A player's name, as they set it: past any game's entry field, Zero Hour's 12 among them
/// (02-engine-core.md, The name is a setting).
pub type PlayerName = TrimmedText<32>;

impl<const MOST_CHARS: usize> TrimmedText<MOST_CHARS> {
    pub const MOST_CHARS: usize = MOST_CHARS;

    /// The text of `text`, its whitespace at both ends trimmed.
    pub fn new(text: &str) -> Result<Self, TrimmedTextError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(TrimmedTextError::Empty);
        }
        if text.chars().count() > MOST_CHARS {
            return Err(TrimmedTextError::TooLong);
        }
        if text.chars().any(char::is_control) {
            return Err(TrimmedTextError::Control);
        }
        Ok(Self(text.into()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl PlayerName {
    /// The characters of a name a key shows as: `npub1` and seven of the key's.
    const OF_KEY_CHARS: usize = 12;

    /// The name of a player who set none: the first twelve characters of their main key's NIP-19
    /// `npub`, as Nostr's clients show a key of no profile (02-engine-core.md, The name is a
    /// setting).
    pub fn of_key(key: &MainKey) -> Self {
        let mut npub = String::new();
        bech32::encode("npub", key.as_bytes(), &mut npub);
        npub.truncate(Self::OF_KEY_CHARS);
        Self::new(&npub).expect("an npub's start is a name")
    }
}

impl<const MOST_CHARS: usize> fmt::Display for TrimmedText<MOST_CHARS> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl<const MOST_CHARS: usize> TryFrom<String> for TrimmedText<MOST_CHARS> {
    type Error = TrimmedTextError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(&text)
    }
}

impl<const MOST_CHARS: usize> From<TrimmedText<MOST_CHARS>> for String {
    fn from(text: TrimmedText<MOST_CHARS>) -> Self {
        text.0.into()
    }
}

#[cfg(test)]
mod tests;
