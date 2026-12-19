use std::num::NonZeroU8;

use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::{BlockKinds, IniLine, IniText};

/// What the import reads of a language's `Language.ini`, as `GlobalLanguage`'s field parse table
/// reads it: of the military captions, `MilitaryCaptionSpeed`, the frames between two letters;
/// `MilitaryCaptionDelayMS`, how long a line waits before its first; and the points of
/// `MilitaryCaptionFont`, none for a language of no such font, whose captions take `InGameUI.ini`'s;
/// each its constructor's until a file sets it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LanguageIni {
    pub(crate) caption_speed: u32,
    pub(crate) caption_delay_ms: u32,
    pub(crate) caption_points: Option<NonZeroU8>,
}

impl Default for LanguageIni {
    fn default() -> Self {
        Self {
            caption_speed: 0,
            caption_delay_ms: 750,
            caption_points: None,
        }
    }
}

impl LanguageIni {
    /// Reads one INI file, its `Language` block's fields replacing those read before; an error for
    /// a speed or a delay below 0, or a font's points of none or past 255.
    pub(crate) fn read(&mut self, bytes: &[u8]) -> Result<(), IniError> {
        for block in IniText::of(bytes)
            .lines()
            .blocks(BlockKinds::One("language"))
        {
            for line in &block?.fields {
                let count = |line: &IniLine<'_>| {
                    u32::try_from(line.int()?).map_err(|_| IniError::Range { line: line.number })
                };
                match line.word() {
                    "militarycaptionspeed" => self.caption_speed = count(line)?,
                    "militarycaptiondelayms" => self.caption_delay_ms = count(line)?,
                    "militarycaptionfont" => self.caption_points = Some(Self::points(line)?),
                    _ => {}
                }
            }
        }
        Ok(())
    }

    /// The points of a font's line, the token after its name, as `parseFontDesc` reads `"Courier
    /// New" 12 No`, a name of spaces within quotes.
    fn points(line: &IniLine<'_>) -> Result<NonZeroU8, IniError> {
        let name = &line.tokens[1..];
        let quoted = name.first().is_some_and(|first| first.starts_with('"'));
        let words = if quoted {
            let end = name.iter().position(|token| token.ends_with('"'));
            end.ok_or(IniError::NoValue { line: line.number })? + 1
        } else {
            1
        };
        u8::try_from(line.int_at(1 + words)?)
            .ok()
            .and_then(NonZeroU8::new)
            .ok_or(IniError::Range { line: line.number })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_gives_its_captions_speed_delay_and_points() {
        let mut ini = LanguageIni::default();
        let read = |speed, delay, points| LanguageIni {
            caption_speed: speed,
            caption_delay_ms: delay,
            caption_points: NonZeroU8::new(points),
        };
        assert_eq!(ini, read(0, 750, 0));
        // The retail file's lines: the font is the captions', not their title's.
        let text = "Language\n  UnicodeFontName = \"Arial Unicode MS\"\n  MilitaryCaptionSpeed = 1;  ;// speed\n  \
                    MilitaryCaptionTitleFont = \"Courier New\" 14 Yes\n  MilitaryCaptionFont = \"Courier New\" 12 No ;text\n  \
                    MilitaryCaptionDelayMS = 800\nEnd\n";
        ini.read(text.as_bytes()).unwrap();
        assert_eq!(ini, read(1, 800, 12));
        // A name of one word, quoted or not.
        for font in ["Arial 10 No", "\"Arial\" 10 No"] {
            let text = format!("Language\n MilitaryCaptionFont = {font}\nEnd\n");
            ini.read(text.as_bytes()).unwrap();
            assert_eq!(ini, read(1, 800, 10));
        }
        for wrong in [
            "MilitaryCaptionSpeed = -1",
            "MilitaryCaptionDelayMS = -1",
            "MilitaryCaptionFont = Arial 0 No",
            "MilitaryCaptionFont = Arial 256 No",
        ] {
            let text = format!("Language\n  {wrong}\nEnd\n");
            let error = ini.read(text.as_bytes());
            assert!(matches!(error, Err(IniError::Range { line: 2 })), "{wrong}");
        }
    }
}
