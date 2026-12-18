use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::slice;

use campfire_client_files::{
    BarTexts, BarWindows, ControlBar, LayoutFile, ShortcutBar, ShortcutButton,
};
use campfire_common::DeclaredName;
use campfire_values::TextId;

use crate::zero_hour::archive_path::ArchivePath;
use crate::zero_hour::error::{NameClash, NameError, NameSpace, ZeroHourError};
use crate::zero_hour::format::ini::control_bar_scheme_ini::{
    ControlBarScheme, ControlBarSchemeIni, SchemeWindow,
};
use crate::zero_hour::format::wnd::wnd_file::{WndStates, WndWindow};
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::panel_drop_cause::PanelDropCause;
use crate::zero_hour::rules::archive_layout::ArchiveLayout;
use crate::zero_hour::rules::bar_layouts::BarLayouts;
use crate::zero_hour::stages::layout_import::{self, LayoutImport};
use crate::zero_hour::stages::shortcut_import::ShortcutImport;
use crate::zero_hour::stages::skirmish_start::FactionStart;

/// The control bar: a layout of `ControlBar.wnd` for each scheme a faction's side or the observer
/// takes and of each faction's powers' shortcut bar, each by its name, and the HUD's bar, which
/// names them and the windows the HUD draws in (02-engine-core.md, The control bar is a layout;
/// 02-engine-core.md, The powers' shortcut bar).
#[derive(Debug)]
pub(crate) struct ControlBarImport {
    pub(crate) layouts: BTreeMap<DeclaredName, LayoutFile>,
    pub(crate) bar: ControlBar,
}

/// What the bar is made of: the bar's layouts, the schemes, the factions, and their shortcut bars.
#[derive(Debug, Clone, Copy)]
pub(crate) struct BarSources<'a> {
    pub(crate) layouts: &'a BarLayouts,
    pub(crate) schemes: &'a ControlBarSchemeIni,
    pub(crate) factions: &'a [FactionStart],
    pub(crate) shortcuts: &'a ShortcutImport,
    /// The name of the resource the money line shows.
    pub(crate) money: &'a DeclaredName,
}

/// The side of a player of no faction, whose scheme `setControlBarSchemeByPlayer` takes.
const OBSERVER: &str = "Observer";

/// The scheme's layers the background marker draws, from the bottom, and the foreground marker's,
/// as `drawBackground` draws layers 5 to 3 and `drawForeground` 2 to 0.
const BACKGROUND_LAYERS: [i32; 3] = [5, 4, 3];
const FOREGROUND_LAYERS: [i32; 3] = [2, 1, 0];

/// The command buttons and the queue's, `ButtonCommand01` to `14` and `ButtonQueue01` to `09`, as
/// `ControlBar::init` finds them.
const PLACES: usize = 14;
const QUEUE: usize = 9;

/// The windows `ControlBar::init` leaves hidden that the client does not show: the portrait's,
/// with the upgrades', as the client shows no portrait, and the observer's player.
const HIDDEN: [&str; 2] = ["WinUnitSelected", "ObserverPlayerInfoWindow"];

impl ControlBarImport {
    /// The bar of `sources`' layout for each faction by its side's scheme and for the observer by
    /// its, the windows each scheme sets placed and drawn as it sets them, its image parts drawn
    /// under the background and the foreground markers, and each faction's shortcut bar; a faction
    /// of a side of no scheme takes the observer's, written to the losses; none, written to the
    /// losses, when the observer takes none either.
    pub(crate) fn convert<F: Fn(&str) -> Option<ArchivePath>>(
        sources: BarSources<'_>,
        import: &mut LayoutImport<'_, F>,
    ) -> Result<Option<Self>, ZeroHourError> {
        let BarSources {
            layouts,
            schemes,
            factions,
            shortcuts,
            money,
        } = sources;
        let layout = &layouts.bar;
        let Some(observer) = schemes.of_side(OBSERVER) else {
            import
                .losses
                .drop(Dropped::of(OBSERVER, PanelDropCause::NoScheme));
            return Ok(None);
        };
        let mut laid = LaidSchemes::default();
        let unpicked = laid.layout(layout, observer, import)?;
        let mut picks = BTreeMap::new();
        for faction in factions {
            let side = faction.side.as_deref().unwrap_or_default();
            let name = if let Some(scheme) = schemes.of_side(side) {
                laid.layout(layout, scheme, import)?
            } else {
                (import.losses).drop(Dropped::of(side, PanelDropCause::NoScheme));
                unpicked.clone()
            };
            picks.insert(faction.name.clone(), name);
        }
        let name = |own: &str| -> Result<DeclaredName, ZeroHourError> {
            layout.own_place(own)?;
            Ok(layout_import::window_name(own).expect("a bar's window is named"))
        };
        let numbered = |own: &str, count: usize| -> Result<Vec<DeclaredName>, ZeroHourError> {
            (1..=count)
                .map(|at| name(&format!("{own}{at:02}")))
                .collect()
        };
        let windows = BarWindows {
            panel: name("CommandWindow")?,
            places: numbered("ButtonCommand", PLACES)?,
            queue: numbered("ButtonQueue", QUEUE)?,
            site: name("UnderConstructionWindow")?,
            site_text: name("UnderConstructionDesc")?,
            site_cancel: name("ButtonCancelConstruction")?,
            funds: name("MoneyDisplay")?,
            minimap: name("LeftHUD")?,
            power_bar: name("PowerWindow")?,
            idle_workers: name("ButtonIdleWorker")?,
            perks: name("ButtonGeneral")?,
            beacon: name("ButtonPlaceBeacon")?,
            diplomacy: name("PopupCommunicator")?,
        };
        let id = |id: &str| TextId::new(id).expect("a bar's text id is of letters and `-`");
        let percent = DeclaredName::new(BarTexts::PERCENT).expect("`percent` is a name");
        let texts = BarTexts {
            funds: import.printf_text(
                id("control-bar-funds"),
                "GUI:ControlBarMoneyDisplay",
                slice::from_ref(money),
            ),
            site: import.printf_text(
                id("control-bar-site"),
                "CONTROLBAR:UnderConstructionDesc",
                &[percent],
            ),
        };
        let mut drawn = laid.layouts;
        let shortcuts = Self::shortcuts(layouts, shortcuts, &mut drawn, import)?;
        let bar = ControlBar {
            choice: FactionStart::choice(),
            layouts: picks,
            unpicked,
            windows,
            texts,
            shortcuts,
        };
        Ok(Some(Self {
            layouts: drawn,
            bar,
        }))
    }

    /// The shortcut bar of each faction of `shortcuts`, its layout of `layouts`' by its window,
    /// laid once and added to `laid` as `shortcuts_` and its faction's name, as many buttons as
    /// its count, each `ButtonCommand` and `ButtonParent` of its number, as
    /// `initSpecialPowershortcutBar` finds them; an error for a window its layout lacks, or a
    /// name past a name's bytes.
    fn shortcuts<F: Fn(&str) -> Option<ArchivePath>>(
        layouts: &BarLayouts,
        shortcuts: &ShortcutImport,
        laid: &mut BTreeMap<DeclaredName, LayoutFile>,
        import: &mut LayoutImport<'_, F>,
    ) -> Result<BTreeMap<DeclaredName, ShortcutBar>, ZeroHourError> {
        let mut converted: BTreeMap<&str, LayoutFile> = BTreeMap::new();
        let mut bars = BTreeMap::new();
        for (faction, held) in &shortcuts.bars {
            let layout = (layouts.shortcuts.get(&held.window)).expect(
                "the rules read the layout of each shortcut bar of a template a player plays",
            );
            let file = match converted.entry(&held.window) {
                Entry::Occupied(file) => file.get().clone(),
                Entry::Vacant(vacant) => vacant.insert(import.layout(layout)?).clone(),
            };
            let spelled = format!("shortcuts_{}", faction.as_str());
            let name = DeclaredName::new(&spelled).ok_or(NameError::TooLong(spelled))?;
            let own = |own: &str| -> Result<DeclaredName, ZeroHourError> {
                layout.own_place(own)?;
                Ok(layout_import::window_name(own).expect("a shortcut bar's window is named"))
            };
            let buttons = (1..=held.count)
                .map(|at| {
                    Ok(ShortcutButton {
                        button: own(&format!("ButtonCommand{at}"))?,
                        frame: own(&format!("ButtonParent{at}"))?,
                    })
                })
                .collect::<Result<_, ZeroHourError>>()?;
            bars.insert(
                faction.clone(),
                ShortcutBar {
                    layout: name.clone(),
                    root: own("GenPowersShortcutBarParent")?,
                    buttons,
                    actions: held.actions.clone(),
                },
            );
            laid.insert(name, file);
        }
        Ok(bars)
    }

    /// `layout` as `scheme` sets it, as `ControlBarScheme::init` and the stage the bar starts in
    /// set it: each window it sets at its corners, scaled from the scheme's resolution to the
    /// layout's, and drawing its images; the right HUD drawing its image, as of no portrait; the
    /// windows of `HIDDEN` hidden; and its image parts, each drawn under its marker by its layer,
    /// in the order the scheme gives each layer's.
    fn schemed(
        layout: &ArchiveLayout,
        scheme: &ControlBarScheme,
    ) -> Result<ArchiveLayout, ZeroHourError> {
        let mut schemed = layout.clone();
        let size = schemed.file.size;
        let scale = |point: [i32; 2]| -> [i32; 2] {
            let [x, y] = point.map(i64::from);
            let axis = |value: i64, at: usize| {
                let from = i64::from(scheme.resolution[at]);
                let to = i64::from(size[at]);
                let scaled = if from > 0 { value * to / from } else { value };
                i32::try_from(scaled).expect("a corner scaled to a layout's size fits i32")
            };
            [axis(x, 0), axis(y, 1)]
        };
        for (&window, look) in &scheme.windows {
            let own = schemed.own_window(window.own_name())?;
            if let (Some(upper_left), Some(lower_right)) = (look.upper_left, look.lower_right) {
                let [left, top] = scale(upper_left);
                let [right, bottom] = scale(lower_right);
                own.rect = [left, top, right, bottom];
            }
            let images = WndStates {
                enabled: look.enabled.as_deref(),
                disabled: look.disabled.as_deref(),
                hilite: look.hilite.as_deref(),
            };
            if images != WndStates::default() {
                own.set_images(images);
            }
        }
        for own in HIDDEN {
            schemed.own_window(own)?.status.hidden = true;
        }
        for (marker, layers) in [
            ("BackgroundMarker", BACKGROUND_LAYERS),
            ("ForegroundMarker", FOREGROUND_LAYERS),
        ] {
            let at = schemed.own_place(marker)?;
            let parts = layers.into_iter().flat_map(|layer| {
                (scheme.parts.iter())
                    .filter(move |part| part.drawn_layer() == layer)
                    .filter_map(|part| {
                        let image = part.image.as_deref()?;
                        let [left, top] = scale(part.position);
                        let end = [
                            part.position[0] + part.size[0],
                            part.position[1] + part.size[1],
                        ];
                        let [right, bottom] = scale(end);
                        Some(WndWindow::image([left, top, right, bottom], image))
                    })
            });
            schemed.file.add_children(at, parts);
        }
        Ok(schemed)
    }
}

/// The layouts of the schemes the sides took, each by its name, and the scheme each is of, by its
/// name.
#[derive(Debug, Default)]
struct LaidSchemes {
    layouts: BTreeMap<DeclaredName, LayoutFile>,
    schemes: BTreeMap<DeclaredName, String>,
}

impl LaidSchemes {
    /// The name of the layout of `scheme`, `control_bar_` and its name in snake case, its layout
    /// of `layout` laid the first time a side takes it; an error for a name past a name's bytes,
    /// or one another scheme's name gives.
    fn layout<F: Fn(&str) -> Option<ArchivePath>>(
        &mut self,
        layout: &ArchiveLayout,
        scheme: &ControlBarScheme,
        import: &mut LayoutImport<'_, F>,
    ) -> Result<DeclaredName, ZeroHourError> {
        let spelled = format!("control_bar_{}", scheme.name);
        let name = layout_import::window_name(&spelled).ok_or(NameError::TooLong(spelled))?;
        match self.schemes.get(&name) {
            Some(first) if first.eq_ignore_ascii_case(&scheme.name) => {}
            Some(first) => {
                return Err(NameError::Clash(NameClash {
                    space: NameSpace::Scheme,
                    first: first.clone(),
                    second: scheme.name.clone(),
                })
                .into());
            }
            None => {
                let schemed = ControlBarImport::schemed(layout, scheme)?;
                self.layouts.insert(name.clone(), import.layout(&schemed)?);
                self.schemes.insert(name.clone(), scheme.name.clone());
            }
        }
        Ok(name)
    }
}

impl SchemeWindow {
    /// Its window's own name in `ControlBar.wnd`.
    const fn own_name(self) -> &'static str {
        match self {
            Self::Options => "ButtonOptions",
            Self::IdleWorker => "ButtonIdleWorker",
            Self::Chat => "PopupCommunicator",
            Self::Beacon => "ButtonPlaceBeacon",
            Self::General => "ButtonGeneral",
            Self::Toggle => "ButtonLarge",
            Self::UnderAttack => "WinUAttack",
            Self::Money => "MoneyDisplay",
            Self::PowerBar => "PowerWindow",
            Self::ExpBar => "ExpBarForeground",
            Self::RightHud => "RightHUD",
        }
    }
}

#[cfg(test)]
mod tests;
