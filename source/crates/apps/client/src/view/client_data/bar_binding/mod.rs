use std::collections::BTreeMap;

use campfire_client_files::{BarWindows, ControlBar, LayoutFile, WindowKind};
use campfire_common::DeclaredName;

use crate::layout_bind_error::LayoutBindError;

/// The control bar bound to its layouts: the choice whose pick takes a player's layout, each
/// value's layout by its place among them, the place of the layout of a player of no such pick,
/// and each layout with the places of the windows the HUD draws in (control-bar.md, The control
/// bar is a layout).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BarBinding {
    pub(crate) choice: DeclaredName,
    pub(crate) picks: BTreeMap<DeclaredName, usize>,
    pub(crate) unpicked: usize,
    pub(crate) layouts: Vec<BoundBar>,
}

/// A layout of the bar, and the places of its windows the HUD draws in.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BoundBar {
    pub(crate) layout: LayoutFile,
    pub(crate) places: BarPlaces,
}

/// The places among a bar's layout's windows of those the HUD draws in, as `BarWindows` names
/// them, the panel's places as many as its grid's cells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BarPlaces {
    pub(crate) panel: usize,
    pub(crate) places: Vec<usize>,
    pub(crate) queue: Vec<usize>,
    pub(crate) site: usize,
    pub(crate) site_text: usize,
    pub(crate) site_cancel: usize,
    pub(crate) funds: usize,
    pub(crate) minimap: usize,
    pub(crate) power_bar: usize,
    pub(crate) idle_workers: usize,
    pub(crate) perks: usize,
}

impl BarBinding {
    /// The bar of `bar` over a panel of `cells` cells, its layouts each of `read`, which gives
    /// none for one it does not read, each read once; an error for a layout `read` gives none of,
    /// for a window a layout lacks, for a text window of no text, and for places other than the
    /// cells.
    pub(crate) fn bind(
        bar: ControlBar,
        cells: usize,
        mut read: impl FnMut(&DeclaredName) -> Option<LayoutFile>,
    ) -> Result<Self, LayoutBindError> {
        if bar.windows.places.len() != cells {
            return Err(LayoutBindError::Places {
                places: bar.windows.places.len(),
                cells,
            });
        }
        let mut names: Vec<DeclaredName> = Vec::with_capacity(bar.layouts.len() + 1);
        let mut place = |name: &DeclaredName| {
            if let Some(at) = names.iter().position(|own| own == name) {
                at
            } else {
                names.push(name.clone());
                names.len() - 1
            }
        };
        let unpicked = place(&bar.unpicked);
        let picks = (bar.layouts.iter())
            .map(|(value, layout)| (value.clone(), place(layout)))
            .collect();
        let layouts = (names.iter())
            .map(|name| {
                let layout = read(name).ok_or_else(|| LayoutBindError::NoLayout(name.clone()))?;
                let places = BarPlaces::of(&layout, name, &bar.windows)?;
                Ok(BoundBar { layout, places })
            })
            .collect::<Result<_, LayoutBindError>>()?;
        Ok(Self {
            choice: bar.choice.clone(),
            picks,
            unpicked,
            layouts,
        })
    }

    /// The place among its layouts of a player's whose pick of the choice is `pick`, none for no
    /// pick: its value's, else the unpicked one's.
    pub(crate) fn layout_of(&self, pick: Option<&DeclaredName>) -> usize {
        let at = pick.and_then(|pick| self.picks.get(pick));
        at.copied().unwrap_or(self.unpicked)
    }
}

impl BarPlaces {
    /// The places of `windows` in `layout`, named `name`.
    fn of(
        layout: &LayoutFile,
        name: &DeclaredName,
        windows: &BarWindows,
    ) -> Result<Self, LayoutBindError> {
        let place = |window: &DeclaredName| {
            layout
                .place_of(window.as_str())
                .ok_or_else(|| LayoutBindError::NoWindow {
                    layout: name.clone(),
                    window: window.clone(),
                })
        };
        let text = |window: &DeclaredName| {
            let at = place(window)?;
            let shown = layout.windows()[at].text.is_some()
                && !matches!(layout.windows()[at].kind, WindowKind::ListBox(_));
            if shown {
                Ok(at)
            } else {
                Err(LayoutBindError::Kind {
                    layout: name.clone(),
                    window: window.clone(),
                    kind: "text",
                })
            }
        };
        let all = |windows: &[DeclaredName]| -> Result<Vec<usize>, LayoutBindError> {
            windows.iter().map(place).collect()
        };
        Ok(Self {
            panel: place(&windows.panel)?,
            places: all(&windows.places)?,
            queue: all(&windows.queue)?,
            site: place(&windows.site)?,
            site_text: text(&windows.site_text)?,
            site_cancel: place(&windows.site_cancel)?,
            funds: text(&windows.funds)?,
            minimap: place(&windows.minimap)?,
            power_bar: place(&windows.power_bar)?,
            idle_workers: place(&windows.idle_workers)?,
            perks: place(&windows.perks)?,
        })
    }
}

#[cfg(test)]
mod tests;
