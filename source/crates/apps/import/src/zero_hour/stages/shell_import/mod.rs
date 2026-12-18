use std::collections::BTreeMap;

use campfire_client_files::{
    LayoutFile, MainMenu, MenuAction, MenuButton, ShellCampaign, ShellFile, ShellScreens,
};
use campfire_common::{DeclaredName, MapName};
use campfire_values::Scalar;

use crate::zero_hour::archive_path::ArchivePath;
use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::ini::campaign_ini::{CampaignIni, IniCampaign};
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::loss::loss_log::LossLog;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::rules_names;
use crate::zero_hour::rules::shell_layouts::ShellLayouts;
use crate::zero_hour::stages::layout_import::{self, LayoutImport};
use crate::zero_hour::stages::shell_import::lobby_import::LobbyImport;
use crate::zero_hour::stages::shell_import::options_import::{OptionsImport, OptionsSources};
use crate::zero_hour::stages::shell_import::setup_import::{SetupImport, SetupSources};

/// The shell: each layout by its name, and the shell's file, which names them (09-zero-hour.md,
/// Zero Hour's main menu is its own).
#[derive(Debug)]
pub(crate) struct ShellImport {
    pub(crate) layouts: BTreeMap<DeclaredName, LayoutFile>,
    pub(crate) file: ShellFile,
}

/// The main menu's drop-downs, `dropDownWindows`, the first the one `MainMenuInit` shows, the
/// others hidden until a button shows one.
const MENUS: [&str; 5] = [
    "MapBorder2",
    "MapBorder",
    "MapBorder1",
    "MapBorder3",
    "MapBorder4",
];

/// The buttons that show a drop-down, as `MainMenuSystem` shows each, those that open the
/// skirmish's setup, the options and the LAN lobby, and the one that leaves the game; every other
/// button does what the engine does not yet hold.
const SHOWS: [(&str, &str); 7] = [
    ("ButtonSinglePlayer", "MapBorder"),
    ("ButtonSingleBack", "MapBorder2"),
    ("ButtonMultiplayer", "MapBorder1"),
    ("ButtonMultiBack", "MapBorder2"),
    ("ButtonLoadReplay", "MapBorder3"),
    ("ButtonLoadReplayBack", "MapBorder2"),
    ("ButtonDiffBack", "MapBorder"),
];
/// The buttons that pick a campaign, each of the campaign's name, as `MainMenuSystem` sets each,
/// which then show the drop-down of the difficulty.
const CAMPAIGNS: [(&str, &str); 3] = [
    ("ButtonUSA", "usa"),
    ("ButtonGLA", "gla"),
    ("ButtonChina", "china"),
];
const LEVELS_MENU: &str = "MapBorder4";

/// The buttons that play the picked campaign, each at its level's place among the mode's
/// difficulty's values, as `prepareCampaignGame` sets `DIFFICULTY_EASY` to `DIFFICULTY_HARD`
/// (campaign.md, The difficulty is the mode's option).
const LEVELS: [(&str, i64); 3] = [("ButtonEasy", 0), ("ButtonMedium", 1), ("ButtonHard", 2)];

const ACTIONS: [(&str, MenuAction); 4] = [
    ("ButtonSkirmish", MenuAction::Setup),
    ("ButtonOptions", MenuAction::Options),
    ("ButtonNetwork", MenuAction::Lobby),
    ("ButtonExit", MenuAction::Leave),
];

/// What the shell's menus offer: the skirmish's setup's picks, the options' own settings, and the
/// campaigns of `Campaign.ini` on the maps the import writes.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ShellSources<'a> {
    pub(crate) setup: SetupSources<'a>,
    pub(crate) options: OptionsSources<'a>,
    pub(crate) campaigns: &'a CampaignIni,
    pub(crate) maps: &'a [MapName],
}

impl ShellImport {
    /// The shell of `layouts`, as the game opens its main menu: its first drop-down shown, the
    /// others hidden; its skirmish's setup picking of `sources`, its options' sliders taking the
    /// mode's own of them, its LAN lobby, and the USA's, GLA's and China's campaigns of `sources`,
    /// each written to the losses that has no mission or a mission of a map not imported, whose
    /// buttons then do nothing (campaign.md, A campaign is the shell's list of missions).
    pub(crate) fn convert<F: Fn(&str) -> Option<ArchivePath>>(
        layouts: &ShellLayouts,
        sources: ShellSources<'_>,
        import: &mut LayoutImport<'_, F>,
    ) -> Result<Self, ZeroHourError> {
        let layout_name = DeclaredName::new("main_menu").expect("a layout's name is a name");
        let mut menu = layouts.main_menu.clone();
        for &own in &MENUS[1..] {
            menu.own_window(own)?.status.hidden = true;
        }
        let named = |own: &str| layout_import::window_name(own).expect("a menu's window is named");
        let shows = SHOWS.map(|(button, shown)| (button, MenuAction::Show(named(shown))));
        let campaigns = Self::campaigns(sources, import.losses);
        let picks = (CAMPAIGNS.into_iter())
            .filter(|(_, name)| campaigns.iter().any(|held| held.name.as_str() == *name))
            .map(|(button, name)| {
                let campaign = DeclaredName::new(name).expect("a campaign's name is a name");
                let show = named(LEVELS_MENU);
                (button, MenuAction::Campaign { campaign, show })
            });
        let option =
            DeclaredName::new(rules_names::DIFFICULTY).expect("an option's name is a name");
        let levels =
            (LEVELS.into_iter())
                .filter(|_| !campaigns.is_empty())
                .map(|(button, value)| {
                    let option = option.clone();
                    let value = Scalar::Int(value);
                    (button, MenuAction::PlayCampaign { option, value })
                });
        let buttons = (shows.into_iter().chain(picks).chain(levels).chain(ACTIONS))
            .map(|(button, action)| -> Result<MenuButton, ZeroHourError> {
                menu.own_window(button)?;
                Ok(MenuButton {
                    window: named(button),
                    action,
                })
            })
            .collect::<Result<_, _>>()?;
        let menus = MENUS.iter().map(|own| named(own)).collect();
        let main_menu = MainMenu::new(layout_name.clone(), menus, buttons)?;
        let SetupImport {
            layouts: mut converted,
            setup,
        } = SetupImport::convert(layouts, sources.setup, import)?;
        let options = OptionsImport::convert(layouts, sources.options, import)?;
        let lobby = LobbyImport::convert(layouts, import)?;
        converted.insert(layout_name, import.layout(&menu)?);
        converted.insert(options.name, options.layout);
        converted.insert(lobby.name, lobby.layout);
        let screens = ShellScreens {
            setup: Some(setup),
            options: Some(options.menu),
            lobby: Some(lobby.menu),
        };
        Ok(Self {
            layouts: converted,
            file: ShellFile::new(main_menu, screens, campaigns)?,
        })
    }

    /// The campaigns of `sources` the buttons of `CAMPAIGNS` pick, each of one mission at least and
    /// every mission's map imported; each other written to `losses`.
    fn campaigns(sources: ShellSources<'_>, losses: &mut LossLog) -> Vec<ShellCampaign> {
        let mut campaigns = Vec::with_capacity(CAMPAIGNS.len());
        for (_, name) in CAMPAIGNS {
            let Some(campaign) = sources.campaigns.campaign(name) else {
                continue;
            };
            match Self::missions(campaign, sources.maps) {
                Ok(missions) => campaigns.push(ShellCampaign {
                    name: DeclaredName::new(name).expect("a campaign's name is a name"),
                    missions,
                }),
                Err(map) => losses.drop(ImportLoss::Campaign {
                    campaign: campaign.name.clone(),
                    map,
                }),
            }
        }
        campaigns
    }

    /// The maps of `campaign`'s missions, each of `maps`, by its directory, as the install's maps
    /// are each `Maps\<name>\<name>.map`; the path of the first that is no map of `maps`, or none
    /// for a campaign of no mission.
    fn missions(campaign: &IniCampaign, maps: &[MapName]) -> Result<Vec<MapName>, Option<String>> {
        if campaign.maps.is_empty() {
            return Err(None);
        }
        (campaign.maps.iter())
            .map(|path| {
                let archived = ArchivePath::of(path);
                let names: Vec<&str> = archived.names().collect();
                let ["maps", dir, file] = names[..] else {
                    return Err(Some(path.clone()));
                };
                let name = (file.strip_suffix(".map") == Some(dir))
                    .then(|| ImportName::of(dir.as_bytes()).map().ok())
                    .flatten();
                name.filter(|name| maps.contains(name))
                    .ok_or_else(|| Some(path.clone()))
            })
            .collect()
    }
}

pub(crate) mod lobby_import;
pub(crate) mod options_import;
pub(crate) mod setup_import;

#[cfg(test)]
mod tests;
