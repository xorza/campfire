use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// A radius decal's template, as `RadiusDecalTemplate::parseRadiusDecalTemplate` reads it: its
/// `Texture`, none drawn of an empty one; its `Style`; its opacity at the low and the high of its
/// throb, `OpacityMin` and `OpacityMax`; its throb's period, `OpacityThrobTime`, in
/// milliseconds as written; its `Color`, all 0 for its owner's; and whether its owner alone
/// sees it, `OnlyVisibleToOwningPlayer`; each `RadiusDecalTemplate`'s constructor's until a
/// line sets it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IniDecal {
    pub(crate) texture: String,
    pub(crate) style: DecalStyle,
    pub(crate) opacity: [f32; 2],
    pub(crate) throb_ms: f32,
    pub(crate) color: [u8; 4],
    pub(crate) seen: DecalSeen,
}

/// A decal's `Style`, of the shadow names: `SHADOW_ALPHA_DECAL` alone, which blends its texture
/// by its alpha, or another list of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DecalStyle {
    Alpha,
    Other,
}

/// Who sees a decal: its owner alone, or every player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DecalSeen {
    Owner,
    All,
}

impl IniDecal {
    /// A template before its lines: of no texture, an alpha decal, wholly opaque, throbbing
    /// each second, of its owner's color, which its owner alone sees.
    pub(crate) const fn new() -> Self {
        Self {
            texture: String::new(),
            style: DecalStyle::Alpha,
            opacity: [1.0; 2],
            throb_ms: 1000.0,
            color: [0; 4],
            seen: DecalSeen::Owner,
        }
    }

    /// Takes `line` when it is one of a template's fields, and says whether it was.
    pub(crate) fn set(&mut self, line: &IniLine<'_>) -> Result<bool, IniError> {
        match line.word() {
            "texture" => line.value()?.clone_into(&mut self.texture),
            "style" => {
                let alpha = matches!(&line.tokens[1..], [style] if style.eq_ignore_ascii_case("SHADOW_ALPHA_DECAL"));
                self.style = if alpha {
                    DecalStyle::Alpha
                } else {
                    DecalStyle::Other
                };
            }
            "opacitymin" => self.opacity[0] = line.percent()?,
            "opacitymax" => self.opacity[1] = line.percent()?,
            "opacitythrobtime" => self.throb_ms = line.real()?,
            "color" => self.color = line.color_int()?,
            "onlyvisibletoowningplayer" => {
                self.seen = if line.yes()? {
                    DecalSeen::Owner
                } else {
                    DecalSeen::All
                };
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Its color, none for all 0, which `createRadiusDecal` draws in its owner's; its alpha is
    /// none of it, as `Shadow::setColor` drops it.
    pub(crate) fn rgb(&self) -> Option<[u8; 3]> {
        let [red, green, blue, _] = self.color;
        (self.color != [0; 4]).then_some([red, green, blue])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zero_hour::format::ini::ini_text::IniText;

    #[test]
    fn a_template_reads_its_fields_and_leaves_the_rest() {
        let text = IniText::of(
            b"Texture = SCCGuard_Generic\nStyle = SHADOW_ALPHA_DECAL\nOpacityMin = 50%\n\
              OpacityMax = 75\nOpacityThrobTime = 500\nColor = R:240 G:10 B:0 A:128\n\
              OnlyVisibleToOwningPlayer = No\nRadius = 4\n",
        );
        let mut decal = IniDecal::new();
        let lines = text.lines();
        let taken: Vec<bool> = lines.iter().map(|line| decal.set(&line).unwrap()).collect();
        assert_eq!(taken, [true, true, true, true, true, true, true, false]);
        assert_eq!(
            decal,
            IniDecal {
                texture: "SCCGuard_Generic".to_owned(),
                style: DecalStyle::Alpha,
                opacity: [0.5, 0.75],
                throb_ms: 500.0,
                color: [240, 10, 0, 128],
                seen: DecalSeen::All,
            }
        );
        // Its color drops its alpha; one of all 0 is its owner's.
        assert_eq!(decal.rgb(), Some([240, 10, 0]));
        assert_eq!(IniDecal::new().rgb(), None);
        // A style of another shadow, or of the alpha decal among others, is another.
        for style in ["SHADOW_ADDITIVE_DECAL", "SHADOW_ALPHA_DECAL SHADOW_DECAL"] {
            let text = format!("Style = {style}\n");
            let text = IniText::of(text.as_bytes());
            let mut decal = IniDecal::new();
            let lines = text.lines();
            for line in lines.iter() {
                decal.set(&line).unwrap();
            }
            assert_eq!(decal.style, DecalStyle::Other);
        }
    }
}
