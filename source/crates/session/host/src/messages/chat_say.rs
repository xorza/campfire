use serde::{Deserialize, Serialize};

use crate::messages::chat_text::ChatText;

/// A player's line of chat to its server, which passes it to those it is `to`
/// (control-bar.md, Chat).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatSay {
    pub to: ChatTo,
    pub text: ChatText,
}

/// Whom a line of chat is to: every player and spectator, or the player's allies, the players of
/// the teams friendly to its own and of its own, itself among them, as Zero Hour's
/// `INGAME_CHAT_EVERYONE` and `INGAME_CHAT_ALLIES` choose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChatTo {
    Everyone,
    Allies,
}
