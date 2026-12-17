use serde::{Deserialize, Serialize};

use crate::error::ChatTextError;

/// A line of chat: its text, trimmed, of one character at the least and `MOST_CHARS` at the
/// most, none a control character, which would break the line a client shows it on. Checked
/// as it is made and as it is read, so a peer's message holds no other.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ChatText(Box<str>);

impl ChatText {
    /// The most characters a line holds: past any game's entry field, Zero Hour's 64 among them,
    /// so the protocol cuts no line a client lets its player type, and a bound on what one line
    /// costs the server's relay.
    pub const MOST_CHARS: usize = 255;

    /// The line of `text`, its whitespace at both ends trimmed.
    pub fn new(text: &str) -> Result<Self, ChatTextError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(ChatTextError::Empty);
        }
        if text.chars().count() > Self::MOST_CHARS {
            return Err(ChatTextError::TooLong);
        }
        if text.chars().any(char::is_control) {
            return Err(ChatTextError::Control);
        }
        Ok(Self(text.into()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ChatText {
    type Error = ChatTextError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(&text)
    }
}

impl From<ChatText> for String {
    fn from(text: ChatText) -> Self {
        text.0.into()
    }
}

#[cfg(test)]
mod tests {
    use campfire_codec::Json;

    use super::*;

    #[test]
    fn a_line_is_trimmed_and_holds_one_to_255_characters_and_no_control() {
        assert_eq!(ChatText::new("  gg wp ").unwrap().as_str(), "gg wp");
        assert_eq!(ChatText::new(" \t ").unwrap_err(), ChatTextError::Empty);
        // 255 characters of two bytes each read; 256 do not.
        let most = "é".repeat(255);
        assert_eq!(ChatText::new(&most).unwrap().as_str(), most);
        let past = "é".repeat(256);
        assert_eq!(ChatText::new(&past).unwrap_err(), ChatTextError::TooLong);
        assert_eq!(ChatText::new("a\nb").unwrap_err(), ChatTextError::Control);
        // A peer's line is checked as it is read.
        assert!(Json::parse::<ChatText>("\"a\\u0007\"").is_err());
        let read = Json::parse::<ChatText>("\" hi \"").unwrap();
        assert_eq!(read.as_str(), "hi");
    }
}
