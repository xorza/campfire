use std::collections::BTreeMap;
use std::num::NonZeroU8;

use campfire_client_files::{NamedRow, PlayerColors, SetupPick};
use campfire_common::DeclaredName;
use campfire_mode::{ChoiceData, Offers};
use campfire_values::TextId;

use crate::zero_hour::archive_path::ArchivePath;
use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::ini::multiplayer_ini::MultiplayerIni;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::stages::layout_import::LayoutImport;

/// The mode's choice of a player's color, `color`, one player's each, of the game's
/// `MultiplayerColor`s in their order, each named after its own name without the lead `Color`, as
/// `ColorGold` is `gold` (09-zero-hour.md, A player slot picks its color).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ColorChoice {
    colors: Vec<NamedColor>,
}

/// A color of the choice: its value's name, its sRGB color, and the label of its name in the
/// game's strings, none for a color of none.
#[derive(Debug, Clone, PartialEq, Eq)]
struct NamedColor {
    name: DeclaredName,
    rgb: [u8; 3],
    tooltip: Option<String>,
}

const CHOICE: &str = "color";
const LEAD: &str = "Color";

impl ColorChoice {
    /// The colors of `multiplayer`; an error for a name past a declared name's bytes, or two of
    /// one name, which no pick tells apart.
    pub(crate) fn of(multiplayer: &MultiplayerIni) -> Result<Self, ZeroHourError> {
        let mut colors: Vec<NamedColor> = Vec::with_capacity(multiplayer.colors().len());
        for color in multiplayer.colors() {
            let own = color.name.strip_prefix(LEAD).unwrap_or(&color.name);
            let name = ImportName::latin(own).declared()?;
            if colors.iter().any(|named| named.name == name) {
                return Err(ZeroHourError::ColorTwice(name));
            }
            colors.push(NamedColor {
                name,
                rgb: color.rgb,
                tooltip: color.tooltip.clone(),
            });
        }
        Ok(Self { colors })
    }

    /// The choice's name.
    pub(crate) fn choice() -> DeclaredName {
        DeclaredName::new(CHOICE).expect("the color's choice is a declared name")
    }

    /// The choice, one player's each.
    pub(crate) fn data(&self) -> ChoiceData {
        ChoiceData {
            name: TextId::new("choice-color").expect("the choice's text id"),
            offers: Offers::Values,
            unique: true,
            count: NonZeroU8::MIN,
            slot: None,
            values: self.colors.iter().map(|color| color.name.clone()).collect(),
        }
    }

    /// The color each value draws in.
    pub(crate) fn players(&self) -> PlayerColors {
        PlayerColors {
            choice: Self::choice(),
            values: (self.colors.iter())
                .map(|color| (color.name.clone(), color.rgb))
                .collect::<BTreeMap<_, _>>(),
        }
    }

    /// The setup's rows of the choice: `???` of none, as `PopulateColorComboBox` writes it, then
    /// each color's tooltip, or its name of none, its text `setup-color-<name>` among `import`'s.
    pub(crate) fn setup<F: Fn(&str) -> Option<ArchivePath>>(
        &self,
        import: &mut LayoutImport<'_, F>,
    ) -> SetupPick {
        let mut row = |id: &str, label: &str| {
            let id = TextId::new(&format!("setup-color-{id}")).expect("a row's id");
            import.row_text(id, label)
        };
        let values = (self.colors.iter())
            .map(|color| {
                let own = color.name.as_str();
                NamedRow {
                    name: color.name.clone(),
                    text: row(own, color.tooltip.as_deref().unwrap_or(own)),
                }
            })
            .collect();
        SetupPick {
            choice: Self::choice(),
            unpicked: row("random", "GUI:???"),
            values,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zero_hour::format::ini::multiplayer_ini::samples::MULTIPLAYER;

    #[test]
    fn a_color_is_named_without_its_lead_and_one_name_is_one_color() {
        let mut ini = MultiplayerIni::default();
        ini.read(MULTIPLAYER.as_bytes()).unwrap();
        let colors = ColorChoice::of(&ini).unwrap();
        let name = |text: &str| DeclaredName::new(text).unwrap();
        // `ColorGold` and `ColorRed`, in their order, each one player's.
        let data = colors.data();
        assert_eq!(data.values, [name("gold"), name("red")]);
        assert!(data.unique);
        assert_eq!(data.offers, Offers::Values);
        assert_eq!(
            colors.players(),
            PlayerColors {
                choice: name("color"),
                values: BTreeMap::from(
                    [(name("gold"), [255, 200, 0]), (name("red"), [255, 0, 0]),]
                ),
            }
        );
        // A name of no lead is kept whole, in snake case's letters; a second `ColorRed`, or a
        // `Red` of no lead, names a color already named.
        ini.read(b"MultiplayerColor SkyBlue\n RGBColor = R:1 G:2 B:3\nEnd\n")
            .unwrap();
        let named = ColorChoice::of(&ini).unwrap().data().values;
        assert_eq!(named, [name("gold"), name("red"), name("skyblue")]);
        ini.read(b"MultiplayerColor Red\n RGBColor = R:1 G:2 B:3\nEnd\n")
            .unwrap();
        assert!(matches!(
            ColorChoice::of(&ini),
            Err(ZeroHourError::ColorTwice(twice)) if twice == name("red")
        ));
    }
}
