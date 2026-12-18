use campfire_client_files::{DiplomacyScreen, LayoutFile, PickTexts, StateText};
use campfire_common::DeclaredName;

use crate::layout_bind_error::LayoutBindError;
use crate::view::client_data::named_layout::NamedLayout;

/// The diplomacy screen bound to its layout: the layout, the places of its button that closes it
/// and of each row's windows, the texts of its sides and of its players' states
/// (02-engine-core.md, The diplomacy screen).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DiplomacyBinding {
    pub(crate) layout: LayoutFile,
    pub(crate) close: usize,
    pub(crate) rows: Vec<RowPlaces>,
    pub(crate) sides: Option<PickTexts>,
    pub(crate) playing: StateText,
    pub(crate) out: StateText,
}

/// The places of a row's text windows: its player's, its side's, its team's and its state's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RowPlaces {
    pub(crate) player: usize,
    pub(crate) side: usize,
    pub(crate) team: usize,
    pub(crate) state: usize,
}

impl DiplomacyBinding {
    /// `screen` bound to its layout of `read`; an error for a layout `read` gives none of, a
    /// window it lacks, or a row's window of no text the client may write.
    pub(crate) fn bind(
        screen: DiplomacyScreen,
        read: impl FnOnce(&DeclaredName) -> Option<LayoutFile>,
    ) -> Result<Self, LayoutBindError> {
        let name = &screen.layout;
        let layout = read(name).ok_or_else(|| LayoutBindError::NoLayout(name.clone()))?;
        let named = NamedLayout {
            name,
            layout: &layout,
        };
        let rows = (screen.rows.iter())
            .map(|row| {
                Ok(RowPlaces {
                    player: named.text(&row.player)?,
                    side: named.text(&row.side)?,
                    team: named.text(&row.team)?,
                    state: named.text(&row.state)?,
                })
            })
            .collect::<Result<_, LayoutBindError>>()?;
        Ok(Self {
            close: named.place(&screen.close)?,
            rows,
            sides: screen.sides,
            playing: screen.playing,
            out: screen.out,
            layout,
        })
    }
}

#[cfg(test)]
pub(crate) mod samples {
    use std::collections::BTreeMap;
    use std::num::NonZeroU16;

    use campfire_client_files::{
        ByState, DiplomacyRow, DiplomacyScreen, LayoutFile, LayoutWindow, PickTexts, PixelRect,
        StateText, TextAlign, WindowKind, WindowText,
    };
    use campfire_values::TextId;

    use crate::view::client_data::end_binding::samples::name;

    /// The rows `diplomacy` lays.
    pub(crate) const ROWS: usize = 3;

    /// A layout `diplomacy` of a root, a plain window `close`, a list `list`, and `ROWS` rows of
    /// text windows, each row `n`'s `player<n>`, `side<n>`, `team<n>` and `state<n>`.
    pub(crate) fn layout() -> LayoutFile {
        let text = WindowText {
            id: None,
            size: 8.0,
            align: TextAlign::Centered,
            shadow_offset: [0, 0],
            colors: ByState::default(),
        };
        let window = |own: &str, kind, text| LayoutWindow {
            name: Some(name(own)),
            parent: (own != "root").then_some(0),
            rect: PixelRect::new(0, 0, 10, 10).unwrap(),
            kind,
            draws: ByState::default(),
            text,
            hidden: false,
            disabled: false,
            passes: false,
        };
        let mut laid = vec![
            window("root", WindowKind::Plain, None),
            window("close", WindowKind::Plain, None),
        ];
        for row in 0..ROWS {
            for column in ["player", "side", "team", "state"] {
                let own = format!("{column}{row}");
                laid.push(window(&own, WindowKind::Plain, Some(text.clone())));
            }
        }
        let size = [800, 600].map(|edge| NonZeroU16::new(edge).unwrap());
        LayoutFile::new(size, laid).unwrap()
    }

    /// The screen of the layout `diplomacy`, of its rows `rows`, its sides the skirmish mode's
    /// choice `faction`'s value `base`, written as its text `base`, `Base`, and its states its
    /// texts `open`, `Open`, in green, and `alone`, `None`, in red.
    pub(crate) fn screen(rows: usize) -> DiplomacyScreen {
        let row = |at: usize| DiplomacyRow {
            player: name(&format!("player{at}")),
            side: name(&format!("side{at}")),
            team: name(&format!("team{at}")),
            state: name(&format!("state{at}")),
        };
        let id = |id: &str| TextId::new(id).unwrap();
        DiplomacyScreen {
            layout: name("diplomacy"),
            close: name("close"),
            rows: (0..rows).map(row).collect(),
            sides: Some(PickTexts {
                choice: name("faction"),
                texts: BTreeMap::from([(name("base"), id("base"))]),
            }),
            playing: StateText {
                text: id("open"),
                color: [0, 255, 0],
            },
            out: StateText {
                text: id("alone"),
                color: [255, 0, 0],
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::client_data::diplomacy_binding::samples::{ROWS, layout, screen};
    use crate::view::client_data::end_binding::samples::name;

    #[test]
    fn a_diplomacy_screen_binds_its_close_and_its_rows_texts_and_refuses_any_other() {
        // The root is place 0, the close button 1, and row n's windows 2 + 4n on.
        let bound = DiplomacyBinding::bind(screen(ROWS), |_| Some(layout())).unwrap();
        assert_eq!(bound.close, 1);
        let rows = [0, 1, 2].map(|at| RowPlaces {
            player: 2 + 4 * at,
            side: 3 + 4 * at,
            team: 4 + 4 * at,
            state: 5 + 4 * at,
        });
        assert_eq!(bound.rows, rows);
        assert_eq!(bound.sides, screen(ROWS).sides);
        let refusal = |screen| {
            DiplomacyBinding::bind(screen, |name| (name.as_str() == "diplomacy").then(layout))
                .unwrap_err()
        };
        let mut unread = screen(1);
        unread.layout = name("gone");
        assert_eq!(refusal(unread), LayoutBindError::NoLayout(name("gone")));
        // A fourth row the layout lacks; a close button it lacks; a row's state in the close
        // button, which has no text.
        assert_eq!(
            refusal(screen(ROWS + 1)),
            LayoutBindError::NoWindow {
                layout: name("diplomacy"),
                window: name("player3"),
            }
        );
        let mut closeless = screen(1);
        closeless.close = name("hide");
        assert_eq!(
            refusal(closeless),
            LayoutBindError::NoWindow {
                layout: name("diplomacy"),
                window: name("hide"),
            }
        );
        let mut mute = screen(1);
        mute.rows[0].state = name("close");
        assert_eq!(
            refusal(mute),
            LayoutBindError::Kind {
                layout: name("diplomacy"),
                window: name("close"),
                kind: "text",
            }
        );
    }
}
