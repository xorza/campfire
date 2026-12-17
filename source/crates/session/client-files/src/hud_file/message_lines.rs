use std::num::NonZeroU8;

use serde::{Deserialize, Serialize};

/// The lines of the chat the HUD shows (08-sessions.md, Chat): a column whose top left corner
/// stands `at` logical pixels from the window's, its text `points` high at 96 dots an inch; the
/// `most` newest lines, the newest last, each shown whole for `life_ms` and then fading out over
/// `fade_ms`, as Zero Hour's `InGameUI` shows its messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MessageLines {
    pub at: [u16; 2],
    pub points: NonZeroU8,
    pub most: NonZeroU8,
    pub life_ms: u32,
    pub fade_ms: u32,
}
