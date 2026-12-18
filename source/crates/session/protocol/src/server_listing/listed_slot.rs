use campfire_common::DeclaredName;

use crate::main_key::MainKey;
use crate::trimmed_text::PlayerName;

/// A player slot a listing names the holder of: its place, from 0, and who holds it
/// (05-protocol-spec.md, A listing names its players).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedSlot {
    pub player_slot: u16,
    pub holder: SlotHolder,
}

/// Who holds a listed player slot: a player, by their main key and their name when their join
/// carried one, or a bot, by the mode's name of it when a bot of the mode plays it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotHolder {
    Player {
        main: MainKey,
        name: Option<PlayerName>,
    },
    Bot {
        name: Option<DeclaredName>,
    },
}
