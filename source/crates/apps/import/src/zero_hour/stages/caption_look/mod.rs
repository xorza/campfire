//! How the HUD shows a mission's captions, of the install's settings.

use std::num::{NonZeroU8, NonZeroU16, NonZeroU32};

use campfire_client_files::CaptionLook;
use campfire_math::Num;

use crate::zero_hour::format::ini::in_game_ui_ini::InGameUiIni;
use crate::zero_hour::format::ini::language_ini::LanguageIni;

/// The lines `InGameUI` shows of a caption, `MAX_SUBTITLE_LINES`.
const LINES: NonZeroU8 = NonZeroU8::new(4).expect("4 is not 0");

/// The screen the caption's position is of, in pixels.
const SCREEN: [i64; 2] = [800, 600];

/// The frames of a minute, and of the block's blink, as `InGameUI::update` counts them.
const FRAMES_PER_MINUTE: u32 = 30 * 60;
const BLINK_FRAMES: u32 = 10;

/// The alpha a caption starts its fade from.
const WHOLE_ALPHA: u32 = 255;

/// The look of the captions of `ui`, typed as `language` says (03-game-scripting.md, A caption is
/// the match's): at their position, a share of the screen of 800 × 600, in the language's font's
/// points, else `ui`'s, a letter every frame past its speed; fading, once its time is up, over the
/// frames `InGameUI::update` takes to lower its alpha to none, each by a tenth of the frames since,
/// rounded down.
pub(crate) fn of(ui: &InGameUiIni, language: &LanguageIni) -> CaptionLook {
    let per_min = FRAMES_PER_MINUTE / language.caption_speed.saturating_add(1);
    let per_min = u16::try_from(per_min).expect("at most 1800 a minute");
    let (mut alpha, mut frames) = (WHOLE_ALPHA, 0);
    while alpha > 0 {
        frames += 1;
        alpha = alpha.saturating_sub(frames / 10);
    }
    let [x, y] = ui.caption_at.map(i64::from);
    let [width, height] = SCREEN;
    CaptionLook {
        at: [
            Num::int(x) / Num::int(width),
            Num::int(y) / Num::int(height),
        ],
        points: language.caption_points.unwrap_or(ui.caption_points),
        color: ui.caption_color,
        lines: LINES,
        letters_per_min: NonZeroU16::new(per_min).unwrap_or(NonZeroU16::MIN),
        delay_ms: language.caption_delay_ms,
        blink_ms: NonZeroU32::new(BLINK_FRAMES * 1000 / 30).expect("10 frames take time"),
        fade_ms: (frames * 1000 + 15) / 30,
    }
}

#[cfg(test)]
mod tests;
