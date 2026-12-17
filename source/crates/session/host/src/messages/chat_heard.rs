use campfire_common::PlayerSlot;
use serde::{Deserialize, Serialize};

use crate::messages::chat_text::ChatText;

/// A line of chat the server passes on: the player slot that said it, and its text, which shows
/// alike whomever it was to, as Zero Hour's `processChat` shows it (control-bar.md, Chat).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatHeard {
    pub from: PlayerSlot,
    pub text: ChatText,
}
