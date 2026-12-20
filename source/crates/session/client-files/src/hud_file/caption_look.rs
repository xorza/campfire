use std::num::{NonZeroU8, NonZeroU16, NonZeroU32};

use campfire_math::Num;
use serde::{Deserialize, Serialize};

/// The mode's captions the HUD shows (03-game-scripting.md, A caption is the match's): a column
/// whose top left corner stands `at` of the window's width and height from its own, its text
/// `points` high at 96 dots an inch in an sRGB `color`; typed a letter at a time, `letters_per_min`
/// of them, each line `delay_ms` after the one before it, up to its first `lines`, a block that
/// shows and hides each `blink_ms` standing where the next letter comes; shown while the caption
/// stands, then fading over `fade_ms`, as Zero Hour's `InGameUI` types its military captions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaptionLook {
    pub at: [Num; 2],
    pub points: NonZeroU8,
    pub color: [u8; 4],
    pub lines: NonZeroU8,
    pub letters_per_min: NonZeroU16,
    pub delay_ms: u32,
    pub blink_ms: NonZeroU32,
    pub fade_ms: u32,
}
