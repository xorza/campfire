use std::collections::BTreeMap;

use campfire_client_files::{BarTexts, BarWindows, ControlBar, LayoutFile, ShortcutBar};
use campfire_common::DeclaredName;

use crate::layout_bind_error::LayoutBindError;
use crate::view::client_data::named_layout::NamedLayout;

/// The control bar bound to its layouts: the choice whose pick takes a player's layout, each
/// value's layout by its place among them, the place of the layout of a player of no such pick,
/// each layout with the places of the windows the HUD draws in, the mode's texts of its lines, and
/// the shortcut bar of each value of one (02-engine-core.md, The control bar is a layout;
/// 02-engine-core.md, The powers' shortcut bar).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BarBinding {
    pub(crate) choice: DeclaredName,
    pub(crate) picks: BTreeMap<DeclaredName, usize>,
    pub(crate) unpicked: usize,
    pub(crate) layouts: Vec<BoundBar>,
    pub(crate) texts: BarTexts,
    pub(crate) shortcuts: BTreeMap<DeclaredName, BoundShortcuts>,
}

/// A shortcut bar bound to its layout: the layout, the places of its root and of each button's
/// windows, and the actions it fills its buttons with.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BoundShortcuts {
    pub(crate) layout: LayoutFile,
    pub(crate) root: usize,
    pub(crate) buttons: Vec<ShortcutPlaces>,
    pub(crate) actions: Vec<DeclaredName>,
}

/// The places of a shortcut bar's button and of its frame among its layout's windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ShortcutPlaces {
    pub(crate) button: usize,
    pub(crate) frame: usize,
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
    pub(crate) beacon: usize,
    pub(crate) diplomacy: usize,
}

impl BarBinding {
    /// The bar of `bar` over a panel of `cells` cells, its layouts and its shortcut bars' each of
    /// `read`, which gives none for one it does not read, each of the bar's read once; an error
    /// for a layout `read` gives none of, for a window a layout lacks, for a text window of no
    /// text, and for places other than the cells.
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
        let shortcuts = (bar.shortcuts.iter())
            .map(|(value, shortcuts)| {
                Ok((value.clone(), BoundShortcuts::bind(shortcuts, &mut read)?))
            })
            .collect::<Result<_, LayoutBindError>>()?;
        Ok(Self {
            choice: bar.choice.clone(),
            picks,
            unpicked,
            layouts,
            texts: bar.texts.clone(),
            shortcuts,
        })
    }

    /// The place among its layouts of a player's whose pick of the choice is `pick`, none for no
    /// pick: its value's, else the unpicked one's.
    pub(crate) fn layout_of(&self, pick: Option<&DeclaredName>) -> usize {
        let at = pick.and_then(|pick| self.picks.get(pick));
        at.copied().unwrap_or(self.unpicked)
    }
}

impl BoundShortcuts {
    /// `shortcuts` bound to its layout of `read`; an error for a layout `read` gives none of, or a
    /// window it lacks.
    fn bind(
        shortcuts: &ShortcutBar,
        read: &mut impl FnMut(&DeclaredName) -> Option<LayoutFile>,
    ) -> Result<Self, LayoutBindError> {
        let name = &shortcuts.layout;
        let layout = read(name).ok_or_else(|| LayoutBindError::NoLayout(name.clone()))?;
        let named = NamedLayout {
            name,
            layout: &layout,
        };
        let place = |window: &DeclaredName| named.place(window);
        let buttons = (shortcuts.buttons.iter())
            .map(|windows| {
                Ok(ShortcutPlaces {
                    button: place(&windows.button)?,
                    frame: place(&windows.frame)?,
                })
            })
            .collect::<Result<_, LayoutBindError>>()?;
        Ok(Self {
            root: place(&shortcuts.root)?,
            buttons,
            actions: shortcuts.actions.clone(),
            layout,
        })
    }
}

impl BarPlaces {
    /// The places of `windows` in `layout`, named `name`.
    fn of(
        layout: &LayoutFile,
        name: &DeclaredName,
        windows: &BarWindows,
    ) -> Result<Self, LayoutBindError> {
        let named = NamedLayout { name, layout };
        let place = |window: &DeclaredName| named.place(window);
        let text = |window: &DeclaredName| named.text(window);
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
            beacon: place(&windows.beacon)?,
            diplomacy: place(&windows.diplomacy)?,
        })
    }
}

#[cfg(test)]
mod tests;
