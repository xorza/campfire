use std::collections::BTreeMap;
use std::num::NonZeroU8;

use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_decal::IniDecal;
use crate::zero_hour::format::ini::ini_text::IniText;
use crate::zero_hour::format::ini::radius_cursor_type::RadiusCursorType;

/// What the import reads of Zero Hour's `InGameUI.ini` files, as `InGameUI`'s field parse table
/// reads them: `MessagePosition`, where the messages' column starts on the screen;
/// `MessagePointSize`, their font's points; and `MessageDelayMS`, how long each shows before it
/// fades, below 0 none, as `InGameUI::validate` clamps it; `MilitaryCaptionPosition`,
/// `MilitaryCaptionPointSize` and `MilitaryCaptionColor`, where the mission's captions stand, their
/// points and their color; each `InGameUI`'s constructor's until a file sets it; and the decal of each radius cursor whose block a file gives, a block read again
/// setting its fields over those read before.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct InGameUiIni {
    pub(crate) message_at: [u16; 2],
    pub(crate) message_points: NonZeroU8,
    pub(crate) message_delay_ms: u32,
    pub(crate) caption_at: [u16; 2],
    pub(crate) caption_points: NonZeroU8,
    pub(crate) caption_color: [u8; 4],
    pub(crate) cursors: BTreeMap<RadiusCursorType, IniDecal>,
}

impl Default for InGameUiIni {
    fn default() -> Self {
        Self {
            message_at: [10, 10],
            message_points: NonZeroU8::new(10).expect("10 is not 0"),
            message_delay_ms: 5000,
            caption_at: [10, 380],
            caption_points: NonZeroU8::new(12).expect("12 is not 0"),
            caption_color: [200, 200, 30, 255],
            cursors: BTreeMap::new(),
        }
    }
}

/// Where a line of `InGameUI.ini` stands: at the file's top, in its `InGameUI` block, or in one of
/// that block's radius cursors, each a block of its own that `parseRadiusDecalTemplate` reads up
/// to its `End`, of its type, none for a block of no type the import knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Within {
    Top,
    Ui,
    Cursor(Option<RadiusCursorType>),
}

impl InGameUiIni {
    /// Reads one INI file, its `InGameUI` block's fields replacing those read before, and its
    /// radius cursors' blocks' fields; an error for a line at the top but the block's, an `End` there,
    /// a file that ends inside a block, a position off the screen's corner or past a pixel's
    /// `u16`, or a size of no point or past 255.
    pub(crate) fn read(&mut self, bytes: &[u8]) -> Result<(), IniError> {
        let text = IniText::of(bytes);
        let mut within = Within::Top;
        for line in text.lines().iter() {
            let range = || IniError::Range { line: line.number };
            within = match (within, line.word()) {
                (Within::Top, "ingameui") => Within::Ui,
                (Within::Top, "end") => return Err(IniError::StrayEnd { line: line.number }),
                (Within::Top, _) => return Err(IniError::NotBlock { line: line.number }),
                (Within::Cursor(_), "end") => Within::Ui,
                (Within::Ui, "end") => Within::Top,
                (Within::Cursor(None), _) => within,
                (Within::Cursor(Some(cursor)), _) => {
                    let decal = self.cursors.entry(cursor).or_insert_with(IniDecal::new);
                    decal.set(&line)?;
                    within
                }
                (Within::Ui, word) if word.ends_with("radiuscursor") => {
                    Within::Cursor(RadiusCursorType::of_block(word))
                }
                (Within::Ui, word @ ("messageposition" | "militarycaptionposition")) => {
                    let [x, y] = line.int_coord(["X", "Y"])?;
                    let pixel = |at: i32| u16::try_from(at).map_err(|_| range());
                    let at = if word == "messageposition" {
                        &mut self.message_at
                    } else {
                        &mut self.caption_at
                    };
                    *at = [pixel(x)?, pixel(y)?];
                    Within::Ui
                }
                (Within::Ui, word @ ("messagepointsize" | "militarycaptionpointsize")) => {
                    let points = if word == "messagepointsize" {
                        &mut self.message_points
                    } else {
                        &mut self.caption_points
                    };
                    *points = u8::try_from(line.int()?)
                        .ok()
                        .and_then(NonZeroU8::new)
                        .ok_or_else(range)?;
                    Within::Ui
                }
                (Within::Ui, "militarycaptioncolor") => {
                    self.caption_color = line.color_int()?;
                    Within::Ui
                }
                (Within::Ui, "messagedelayms") => {
                    self.message_delay_ms = u32::try_from(line.int()?.max(0))
                        .expect("a whole number of no sign fits a u32");
                    Within::Ui
                }
                (Within::Ui, _) => Within::Ui,
            };
        }
        if within == Within::Top {
            Ok(())
        } else {
            Err(IniError::Unclosed)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_in_game_ui_block_gives_the_messages_and_the_captions_looks() {
        // The constructor's until a file sets them; the retail file's 10, 10, 10 points and its
        // 75000 ms, a radius cursor's block holding its decal's fields alone, and one of no type
        // passed over; a delay below 0 shows none.
        let mut ini = InGameUiIni::default();
        let points = |points| NonZeroU8::new(points).unwrap();
        let constructed = InGameUiIni {
            message_at: [10, 10],
            message_points: points(10),
            message_delay_ms: 5000,
            caption_at: [10, 380],
            caption_points: points(12),
            caption_color: [200, 200, 30, 255],
            cursors: BTreeMap::new(),
        };
        assert_eq!(ini, constructed);
        let text = b"InGameUI\n  MessagePosition = X:12 Y:30\n  \
                     AmbushRadiusCursor\n    MessagePointSize = 3\n    Texture = SCCAmbush\n  End\n  \
                     ToyRadiusCursor\n    Texture = Toy\n  End\n  \
                     MessagePointSize = 11\n  MessageDelayMS = 75000\n  MaxSelectionSize = 0\n  \
                     MilitaryCaptionPosition = X:20 Y:340\n  MilitaryCaptionPointSize = 13\n  \
                     MilitaryCaptionColor = R:255 G:254 B:253 A:252\n\
                     End\n";
        ini.read(text).unwrap();
        let read = InGameUiIni {
            message_at: [12, 30],
            message_points: points(11),
            message_delay_ms: 75000,
            caption_at: [20, 340],
            caption_points: points(13),
            caption_color: [255, 254, 253, 252],
            cursors: BTreeMap::from([(
                RadiusCursorType::Ambush,
                IniDecal {
                    texture: "SCCAmbush".to_owned(),
                    ..IniDecal::new()
                },
            )]),
        };
        assert_eq!(ini, read);
        ini.read(b"InGameUI\n  MessageDelayMS = -5\nEnd\n").unwrap();
        assert_eq!(ini.message_delay_ms, 0);
        for wrong in [
            "MessagePosition = X:-1 Y:10",
            "MessagePointSize = 0",
            "MessagePointSize = 256",
            "MilitaryCaptionPosition = X:1 Y:-1",
            "MilitaryCaptionPointSize = 0",
            "MilitaryCaptionColor = R:256 G:0 B:0",
        ] {
            let text = format!("InGameUI\n  {wrong}\nEnd\n");
            assert_eq!(ini.read(text.as_bytes()), Err(IniError::Range { line: 2 }));
        }
        // A line outside the block, an `End` there, and a block the file ends inside.
        let refused = [
            ("Mouse\nEnd\n", IniError::NotBlock { line: 1 }),
            ("End\n", IniError::StrayEnd { line: 1 }),
            ("InGameUI\n  RadarRadiusCursor\n  End\n", IniError::Unclosed),
        ];
        for (text, error) in refused {
            assert_eq!(ini.read(text.as_bytes()), Err(error));
        }
    }
}
