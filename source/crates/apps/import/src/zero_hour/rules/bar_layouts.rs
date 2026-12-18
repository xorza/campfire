use std::collections::BTreeMap;

use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::ini::player_template_ini::PlayerTemplateIni;
use crate::zero_hour::install::Install;
use crate::zero_hour::rules::archive_layout::ArchiveLayout;

/// The control bar's layouts: the bar's, `Window\ControlBar.wnd`, and each powers' shortcut bar a
/// template a player plays names with a count of buttons, by its name as the template gives it,
/// read once.
#[derive(Debug)]
pub(crate) struct BarLayouts {
    pub(crate) bar: ArchiveLayout,
    pub(crate) shortcuts: BTreeMap<String, ArchiveLayout>,
}

impl BarLayouts {
    /// The bar's layouts of `install`, the shortcut bars' of `templates`; an error for one the
    /// install lacks or that does not read.
    pub(crate) fn read(
        install: &Install,
        templates: &PlayerTemplateIni,
    ) -> Result<Self, ZeroHourError> {
        let mut shortcuts = BTreeMap::new();
        for (_, template) in templates.playable() {
            if let Some(window) = template.shortcuts.window.as_deref()
                && template.shortcuts.count > 0
                && !shortcuts.contains_key(window)
            {
                shortcuts.insert(window.to_owned(), ArchiveLayout::read(install, window)?);
            }
        }
        Ok(Self {
            bar: ArchiveLayout::read(install, "controlbar.wnd")?,
            shortcuts,
        })
    }
}
