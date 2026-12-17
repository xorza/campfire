use std::collections::BTreeMap;

use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniText;

/// What the import reads of Zero Hour's `ControlBarScheme.ini` files, as
/// `ControlBarSchemeManager` reads them: each scheme by its name, of either case; a later block of
/// a scheme's name starts it again, as `newControlBarScheme` resets it.
#[derive(Debug, Default)]
pub(crate) struct ControlBarSchemeIni {
    schemes: BTreeMap<String, ControlBarScheme>,
}

/// What the import reads of a scheme: its `Side`, and the color of a button's clock,
/// `BuildUpClockColor`, `DEFAULT_CLOCK` until its block sets it, as `ControlBarScheme::reset`
/// sets it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ControlBarScheme {
    pub(crate) side: Option<String>,
    pub(crate) clock: [u8; 4],
}

/// The color of a button's clock of no scheme, black at alpha 100, as `ControlBar::init` and
/// `ControlBarScheme::reset` set `GameMakeColor(0,0,0,100)`.
pub(crate) const DEFAULT_CLOCK: [u8; 4] = [0, 0, 0, 100];

impl Default for ControlBarScheme {
    fn default() -> Self {
        Self {
            side: None,
            clock: DEFAULT_CLOCK,
        }
    }
}

impl ControlBarSchemeIni {
    /// Reads one INI file of `ControlBarScheme` blocks, each holding blocks of `ImagePart` up to
    /// their own `End`; an error for an `End` outside a block, another line there, or a block the
    /// file ends inside.
    pub(crate) fn read(&mut self, bytes: &[u8]) -> Result<(), IniError> {
        let text = IniText::of(bytes);
        let lines = text.lines();
        let mut open: Option<(String, ControlBarScheme)> = None;
        let mut parts: usize = 0;
        for line in lines.iter() {
            let Some((_, scheme)) = &mut open else {
                match line.word() {
                    "controlbarscheme" => {
                        let name = line.value()?.to_ascii_lowercase();
                        open = Some((name, ControlBarScheme::default()));
                    }
                    "end" => return Err(IniError::StrayEnd { line: line.number }),
                    _ => return Err(IniError::NotBlock { line: line.number }),
                }
                continue;
            };
            match line.word() {
                "imagepart" => parts += 1,
                "end" if parts > 0 => parts -= 1,
                "end" => {
                    let (name, scheme) = open.take().expect("a block is open");
                    self.schemes.insert(name, scheme);
                }
                _ if parts > 0 => {}
                "side" => scheme.side = Some(line.value()?.to_owned()),
                "buildupclockcolor" => scheme.clock = line.color_int()?,
                _ => {}
            }
        }
        if open.is_some() {
            return Err(IniError::Unclosed);
        }
        Ok(())
    }

    /// Its schemes, in the order of their names.
    pub(crate) fn schemes(&self) -> impl Iterator<Item = (&str, &ControlBarScheme)> {
        self.schemes
            .iter()
            .map(|(name, scheme)| (name.as_str(), scheme))
    }
}

#[cfg(test)]
pub(crate) mod samples {
    /// `Data\INI\ControlBarScheme.ini` of the fixture install: America's scheme, its clock of
    /// alpha 160, and an image part whose `End` closes the part alone.
    pub(crate) const CONTROL_BAR_SCHEMES: &str = "ControlBarScheme America8x6\r
  ScreenCreationRes X:800 Y:600\r
  Side America\r
  BuildUpClockColor R:0 G:0 B:0 A:160\r
  ImagePart\r
    Position X:0 Y:408\r
    Size X:800 Y:191\r
    ImageName InGameUIAmericaBase\r
    Layer 4\r
  End\r
End\r
";
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zero_hour::format::ini::control_bar_scheme_ini::samples::CONTROL_BAR_SCHEMES;

    #[test]
    fn a_scheme_gives_its_side_and_clock_past_its_image_parts_and_a_later_block_starts_it_again() {
        let mut ini = ControlBarSchemeIni::default();
        ini.read(CONTROL_BAR_SCHEMES.as_bytes()).unwrap();
        let america = ControlBarScheme {
            side: Some("America".to_owned()),
            clock: [0, 0, 0, 160],
        };
        let schemes: Vec<_> = ini.schemes().collect();
        assert_eq!(schemes, [("america8x6", &america)]);
        // A later block of the name, of another case, sets no clock, so its clock is the default.
        ini.read(b"ControlBarScheme AMERICA8x6\n Side China\nEnd\nControlBarScheme GLA8x6\nEnd\n")
            .unwrap();
        let china = ControlBarScheme {
            side: Some("China".to_owned()),
            clock: DEFAULT_CLOCK,
        };
        let schemes: Vec<_> = ini.schemes().collect();
        assert_eq!(
            schemes,
            [
                ("america8x6", &china),
                ("gla8x6", &ControlBarScheme::default())
            ]
        );
        let refused = |text: &str| ControlBarSchemeIni::default().read(text.as_bytes());
        assert_eq!(refused("End\n"), Err(IniError::StrayEnd { line: 1 }));
        assert_eq!(
            refused("Side America\n"),
            Err(IniError::NotBlock { line: 1 })
        );
        assert_eq!(
            refused("ControlBarScheme A\n ImagePart\n End\n"),
            Err(IniError::Unclosed)
        );
    }
}
