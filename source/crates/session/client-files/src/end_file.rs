use std::collections::BTreeMap;

use campfire_common::DeclaredName;
use campfire_values::PackagePath;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use crate::client_file::{ClientFile, ClientFormat};
use crate::client_path;
use crate::error::EndFileError;
use crate::panel_icon::PanelIcon;

/// A mode's `client/end.toml`: the screens the client shows as a match ends, the banner of its
/// player's result for its time, then the score screen; a mode of no file ends as before
/// (02-engine-core.md, The end's screens are client data; 02-engine-core.md, A banner, then the score
/// screen).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EndFile {
    pub banners: Banners,
    pub score: ScoreScreen,
}

/// The layouts of the banner of a victory and of a defeat, and how long one shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Banners {
    pub victory: DeclaredName,
    pub defeat: DeclaredName,
    pub shown_ms: u32,
}

/// The score screen: its layout, the windows of each row, from the highest score's, which the
/// client shows for a row it fills, the window that leaves it, and the icon of each pick of a
/// choice, which a row's icon window shows of its player's pick, as Zero Hour's shows each
/// player's faction (04-capabilities/games.md, Rows go by score).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScoreScreen {
    layout: DeclaredName,
    rows: Vec<ScoreRow>,
    leave: DeclaredName,
    #[serde(skip_serializing_if = "Option::is_none")]
    icons: Option<PickIcons>,
}

/// The windows of a row of the score screen: its player's name, its pick's icon, and the cell of
/// each tally, which shows the tally's count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScoreRow {
    pub name: DeclaredName,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<DeclaredName>,
    pub cells: Vec<ScoreCell>,
}

/// A cell of a row: its window, and the tally whose count it shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScoreCell {
    pub window: DeclaredName,
    pub tally: DeclaredName,
}

/// The icon of each value of the choice `choice`, by the value's name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PickIcons {
    pub choice: DeclaredName,
    pub icons: BTreeMap<DeclaredName, PanelIcon>,
}

impl EndFile {
    /// Where a mode's package holds it.
    pub fn path() -> PackagePath {
        client_path::parse("client/end.toml")
    }
}

impl ScoreScreen {
    /// The score screen of `layout`, `rows` from the highest score's, `leave` and `icons`; an
    /// error for no row, for a row whose cells show a tally twice, and for one whose tallies
    /// differ from the first row's, in order, so each column shows one tally.
    pub fn new(
        layout: DeclaredName,
        rows: Vec<ScoreRow>,
        leave: DeclaredName,
        icons: Option<PickIcons>,
    ) -> Result<Self, EndFileError> {
        let first = rows.first().ok_or(EndFileError::NoRow)?;
        for (at, cell) in first.cells.iter().enumerate() {
            if first.cells[..at]
                .iter()
                .any(|before| before.tally == cell.tally)
            {
                return Err(EndFileError::TallyTwice(cell.tally.clone()));
            }
        }
        for (at, row) in rows.iter().enumerate().skip(1) {
            let tallies = row.cells.iter().map(|cell| &cell.tally);
            if !tallies.eq(first.cells.iter().map(|cell| &cell.tally)) {
                return Err(EndFileError::OtherTallies(at));
            }
        }
        Ok(Self {
            layout,
            rows,
            leave,
            icons,
        })
    }

    pub const fn layout(&self) -> &DeclaredName {
        &self.layout
    }

    /// Its rows, from the highest score's, one at least.
    pub fn rows(&self) -> &[ScoreRow] {
        &self.rows
    }

    pub const fn leave(&self) -> &DeclaredName {
        &self.leave
    }

    pub const fn icons(&self) -> Option<&PickIcons> {
        self.icons.as_ref()
    }
}

/// A package's file is untrusted, so a score screen `new` refuses fails to read.
impl<'de> Deserialize<'de> for ScoreScreen {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fields {
            layout: DeclaredName,
            rows: Vec<ScoreRow>,
            leave: DeclaredName,
            #[serde(default)]
            icons: Option<PickIcons>,
        }
        let Fields {
            layout,
            rows,
            leave,
            icons,
        } = Fields::deserialize(deserializer)?;
        Self::new(layout, rows, leave, icons).map_err(D::Error::custom)
    }
}

impl ClientFile for EndFile {
    const FORMAT: ClientFormat = ClientFormat::Toml;
}

#[cfg(test)]
mod tests {
    use campfire_codec::Toml;

    use super::*;
    use crate::pixel_rect::PixelRect;

    fn name(text: &str) -> DeclaredName {
        DeclaredName::new(text).unwrap()
    }

    fn row(at: u8, tallies: &[&str]) -> ScoreRow {
        ScoreRow {
            name: name(&format!("player{at}")),
            icon: Some(name(&format!("icon{at}"))),
            cells: (tallies.iter())
                .map(|tally| ScoreCell {
                    window: name(&format!("{tally}{at}")),
                    tally: name(tally),
                })
                .collect(),
        }
    }

    #[test]
    fn a_score_screen_shows_one_tally_a_column_and_reads_as_it_writes() {
        let icons = PickIcons {
            choice: name("faction"),
            icons: [(
                name("america"),
                PanelIcon {
                    texture: PackagePath::parse("client/textures/sides.ktx2").unwrap(),
                    rect: PixelRect::new(0, 0, 32, 32).unwrap(),
                },
            )]
            .into(),
        };
        let screen =
            |rows| ScoreScreen::new(name("score_screen"), rows, name("ok"), Some(icons.clone()));
        let both = ["built", "lost"];
        let end = EndFile {
            banners: Banners {
                victory: name("victorious"),
                defeat: name("defeat"),
                shown_ms: 4000,
            },
            score: screen(vec![row(0, &both), row(1, &both)]).unwrap(),
        };
        let text = Toml::write(&end);
        assert_eq!(Toml::parse::<EndFile>(&text).unwrap(), end);
        assert_eq!(EndFile::path().as_str(), "client/end.toml");
        assert_eq!(screen(Vec::new()), Err(EndFileError::NoRow));
        assert_eq!(
            screen(vec![row(0, &["built", "built"])]),
            Err(EndFileError::TallyTwice(name("built")))
        );
        // The second row's columns are of other tallies, then of fewer.
        let other = vec![row(0, &both), row(1, &["lost", "built"])];
        assert_eq!(screen(other), Err(EndFileError::OtherTallies(1)));
        let fewer = vec![row(0, &both), row(1, &["built"])];
        assert_eq!(screen(fewer), Err(EndFileError::OtherTallies(1)));
    }
}
