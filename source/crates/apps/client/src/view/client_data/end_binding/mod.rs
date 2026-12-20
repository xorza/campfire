use core::time::Duration;

use campfire_client_files::{EndFile, LayoutFile, ScorePicks, ScoreSides};
use campfire_common::DeclaredName;

use crate::layout_bind_error::LayoutBindError;

/// The mode's own package's end, `client/end.toml`, bound to the layouts it names: its banners'
/// layouts and how long one shows, the score screen's, the place of each window its rows, its
/// cells, its leave button and its sides' backdrop take there, and what it shows of the players'
/// picks, each window found once, as the client starts (02-engine-core.md, The end's screens are
/// client data).
#[derive(Debug)]
pub(crate) struct EndBinding {
    pub(crate) victory: LayoutFile,
    pub(crate) defeat: LayoutFile,
    pub(crate) shown: Duration,
    pub(crate) score: LayoutFile,
    pub(crate) rows: Vec<RowPlaces>,
    pub(crate) leave: usize,
    pub(crate) backdrop: Option<usize>,
    pub(crate) picks: Option<ScorePicks>,
}

/// The places of a score row's windows in the score screen's layout: its player's name, its icon,
/// if it shows one, and its cells, each with the tally it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RowPlaces {
    pub(crate) name: usize,
    pub(crate) icon: Option<usize>,
    pub(crate) cells: Vec<CellPlace>,
}

/// The place of a score cell's window, and the name of the tally it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CellPlace {
    pub(crate) window: usize,
    pub(crate) tally: DeclaredName,
}

impl EndBinding {
    /// The end of `file`, its layouts each of `read`, which gives none for one it does not read;
    /// an error for a layout `read` gives none of, and for a window the score screen's layout
    /// lacks.
    pub(crate) fn bind(
        file: EndFile,
        mut read: impl FnMut(&DeclaredName) -> Option<LayoutFile>,
    ) -> Result<Self, LayoutBindError> {
        let mut layout =
            |name: &DeclaredName| read(name).ok_or_else(|| LayoutBindError::NoLayout(name.clone()));
        let victory = layout(&file.banners.victory)?;
        let defeat = layout(&file.banners.defeat)?;
        let score_name = file.score.layout();
        let score = layout(score_name)?;
        let place = |window: &DeclaredName| {
            score
                .place_of(window.as_str())
                .ok_or_else(|| LayoutBindError::NoWindow {
                    layout: score_name.clone(),
                    window: window.clone(),
                })
        };
        let mut rows = Vec::with_capacity(file.score.rows().len());
        for row in file.score.rows() {
            let cells = (row.cells.iter())
                .map(|cell| {
                    Ok(CellPlace {
                        window: place(&cell.window)?,
                        tally: cell.tally.clone(),
                    })
                })
                .collect::<Result<_, LayoutBindError>>()?;
            rows.push(RowPlaces {
                name: place(&row.name)?,
                icon: row.icon.as_ref().map(place).transpose()?,
                cells,
            });
        }
        let leave = place(file.score.leave())?;
        let sides = file.score.picks().and_then(|picks| picks.sides.as_ref());
        let backdrop = sides.and_then(ScoreSides::backdrop);
        let backdrop = backdrop
            .map(|backdrop| place(&backdrop.window))
            .transpose()?;
        Ok(Self {
            victory,
            defeat,
            shown: Duration::from_millis(u64::from(file.banners.shown_ms)),
            rows,
            leave,
            backdrop,
            picks: file.score.picks().cloned(),
            score,
        })
    }
}

#[cfg(test)]
pub(crate) mod samples {
    use std::num::NonZeroU16;

    use campfire_client_files::{
        Banners, ByState, EndFile, LayoutFile, LayoutWindow, PixelRect, ScoreCell, ScoreRow,
        ScoreScreen, WindowKind,
    };
    use campfire_common::DeclaredName;

    pub(crate) fn name(text: &str) -> DeclaredName {
        DeclaredName::new(text).unwrap()
    }

    fn window(own: &str, parent: Option<u16>, hidden: bool) -> LayoutWindow {
        LayoutWindow {
            name: Some(name(own)),
            parent,
            rect: PixelRect::new(0, 0, 10, 10).unwrap(),
            kind: WindowKind::Plain,
            draws: ByState::default(),
            text: None,
            hidden,
            disabled: false,
            passes: false,
        }
    }

    /// A layout of `width` by 600 of a root and `children` under it.
    pub(crate) fn layout(width: u16, children: &[(&str, bool)]) -> LayoutFile {
        let mut windows = vec![window("root", None, false)];
        windows.extend((children.iter()).map(|&(own, hidden)| window(own, Some(0), hidden)));
        let size = [width, 600].map(|edge| NonZeroU16::new(edge).unwrap());
        LayoutFile::new(size, windows).unwrap()
    }

    /// An end of a banner of each result, shown for 4 s, and a score screen of one row, its name and
    /// a cell of the tally `kills`, and its leave button.
    pub(crate) fn end_file() -> EndFile {
        let row = ScoreRow {
            name: name("player0"),
            icon: None,
            cells: vec![ScoreCell {
                window: name("kills0"),
                tally: name("kills"),
            }],
        };
        EndFile {
            banners: Banners {
                victory: name("victory"),
                defeat: name("defeat"),
                shown_ms: 4000,
            },
            score: ScoreScreen::new(name("score"), vec![row], name("leave"), None).unwrap(),
        }
    }

    /// The layouts of `end_file`, each told apart by its width: the victory's 801, the defeat's 802,
    /// the score screen's 800.
    pub(crate) fn read(layout_name: &DeclaredName) -> Option<LayoutFile> {
        match layout_name.as_str() {
            "victory" => Some(layout(801, &[])),
            "defeat" => Some(layout(802, &[])),
            "score" => Some(layout(
                800,
                &[("player0", true), ("kills0", true), ("leave", false)],
            )),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
