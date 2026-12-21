use std::path::{Path, PathBuf};
use std::sync::Arc;

use bevy::DefaultPlugins;
use bevy::app::{App, PluginGroup};
use bevy::asset::AssetApp;
use bevy::log::LogPlugin;
use bevy::state::app::StatesPlugin;
use bevy::time::TimePlugin;
use bevy::window::{ExitCondition, Window, WindowPlugin};
use campfire_app_threads::OneThreadPlugins;
use campfire_common::EnumAll;
use campfire_declarations::CapabilitySet;
use campfire_host::{ClientLayout, Pace, ReportCamera};
use campfire_package::ModePackages;
use campfire_session::PacedRunnerPlugin;
use campfire_sim::Capability;

use crate::action_names::ActionNamesPlugin;
use crate::build_preview::BuildPreviewPlugin;
use crate::chat::ChatPlugin;
use crate::command_panel::CommandPanelPlugin;
use crate::command_panel::upgrade_conflicts::UpgradeConflictsPlugin;
use crate::control_bar::ControlBarPlugin;
use crate::control_groups::ControlGroupsPlugin;
use crate::diplomacy::DiplomacyPlugin;
use crate::end_screens::EndScreensPlugin;
use crate::gather_click::GatherClickPlugin;
use crate::hud::HudPlugin;
use crate::inventory_bar::InventoryBarPlugin;
use crate::item_names::ItemNamesPlugin;
use crate::learn_keys::LearnKeysPlugin;
use crate::local_keys::LocalKeysPlugin;
use crate::orders::OrdersPlugin;
use crate::perk_panel::PerkPanelPlugin;
use crate::player_settings::settings_file::SettingsFile;
use crate::pointer::unit_picking::UnitPickingPlugin;
use crate::power_bar::PowerBarPlugin;
use crate::public_timers::PublicTimersPlugin;
use crate::rally_click::RallyClickPlugin;
use crate::repair_click::RepairClickPlugin;
use crate::report::ReportPlugin;
use crate::selecting::SelectingPlugin;
use crate::selection_keys::SelectionKeysPlugin;
use crate::shop_panel::ShopPanelPlugin;
use crate::use_click::UseClickPlugin;
use crate::view::ViewPlugin;
use crate::view::area_view::AreaViewPlugin;
use crate::view::captions::CaptionsPlugin;
use crate::view::client_data::ClientFilesPlugin;
use crate::view::effects::EffectsPlugin;
use crate::view::effects::topple_plays::TopplePlaysPlugin;
use crate::view::fog::FogPlugin;
use crate::view::ground_decals::GroundDecalsPlugin;
use crate::view::look_states::LookStatesPlugin;
use crate::view::minimap::MinimapPlugin;
use crate::view::package_source::PackageAssets;
use crate::view::package_source::package_loads::PackageLoads;
use crate::view::player_camera::PlayerCameraPlugin;
use crate::view::producer_doors::ProducerDoorsPlugin;
use crate::view::scene_view::SceneViewPlugin;
use crate::view::screen_fade::ScreenFadePlugin;
use crate::view::shot_stand_ins::ShotStandInsPlugin;
use crate::view::sounds::SoundsPlugin;
use crate::view::tag_marks::TagMarksPlugin;
use crate::view::terrain_view::TerrainViewPlugin;
use crate::view::unit_models::UnitModelsPlugin;
use crate::view::view_console::ViewConsolePlugin;
use crate::view::weapon_clips::WeaponClipsPlugin;
use crate::view::weather_fall::WeatherFallPlugin;
use crate::vitals_overlay::VitalsOverlayPlugin;
use crate::window_layouts::WindowLayoutsPlugin;
use crate::window_leave::WindowLeavePlugin;
use crate::window_vitals::WindowVitalsPlugin;
use crate::window_vitals::pass_clocks::PassTimes;

/// A part of a window's end, one entry of the client's one list: the matches it joins, the
/// capabilities a mode holds for it, and the plugin it adds, so a client of any mode adds what the
/// mode's capabilities serve and no system takes a part of a capability the mode lacks
/// (12-client.md, A client module list).
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumAll)]
pub(crate) enum ClientModule {
    /// The window, its renderer, and the packages' asset source.
    Window,
    /// The keys of a local match: its pause, its speed, its saves.
    LocalKeys,
    /// The report chord, of a window that keeps a data directory.
    Report,
    /// The panel of the client's vitals, on its chord.
    VitalsOverlay,
    ClientFiles,
    View,
    ShotStandIns,
    AreaView,
    PlayerCamera,
    UnitPicking,
    UnitModels,
    LookStates,
    TagMarks,
    WeaponClips,
    ProducerDoors,
    TerrainView,
    Fog,
    Minimap,
    Effects,
    GroundDecals,
    /// A map's weather, of a map that gives one.
    WeatherFall,
    /// The match's fade over the world's view.
    ScreenFade,
    /// The match's stage: its letterbox, its gray, the panels, the marks and the input it takes.
    SceneView,
    /// The match's caption, of a HUD file that gives its look.
    Captions,
    TopplePlays,
    Sounds,
    Hud,
    /// The control bar, of a HUD file that gives one, whose windows the HUD's parts move into.
    ControlBar,
    /// The chat's entry and its lines.
    Chat,
    /// The diplomacy screen, of a HUD file that gives one.
    Diplomacy,
    Selecting,
    ControlGroups,
    SelectionKeys,
    Orders,
    GatherClick,
    RepairClick,
    UseClick,
    RallyClick,
    LearnKeys,
    PerkPanel,
    ItemNames,
    ShopPanel,
    InventoryBar,
    ActionNames,
    CommandPanel,
    PowerBar,
    PublicTimers,
    UpgradeConflicts,
    BuildPreview,
    WindowLayouts,
    EndScreens,
}

/// The client's own end: a bot's, whose script the sim client plays, with no window, or a
/// window's, which draws the match, with what it keeps of the match, the player's settings, the
/// directory of the mode it plays, a replayed report's camera, where the window's starts, and
/// whether it times its render passes.
#[derive(Debug)]
pub(crate) enum ClientEnd {
    Bot,
    Window {
        keeps: WindowKeeps,
        settings: SettingsFile,
        mode_dir: PathBuf,
        camera: Option<ReportCamera>,
        passes: PassTimes,
    },
}

/// What the modules of a window's end read as they add their plugins: the mode's packages and
/// directory, what the window keeps of its match, the player's settings, a replayed report's
/// camera, and whether the window times its render passes.
#[derive(Debug)]
struct WindowCx<'a> {
    packages: &'a Arc<ModePackages>,
    mode_dir: &'a Path,
    keeps: &'a WindowKeeps,
    settings: &'a SettingsFile,
    camera: Option<&'a ReportCamera>,
    passes: PassTimes,
}

/// What a window's end keeps of its match, which some modules need: no data directory, the
/// client's data directory of a remote match, or that of a local match and the pace of its
/// server, which its keys change.
#[derive(Debug)]
pub(crate) enum WindowKeeps {
    Nothing,
    Remote { data: ClientLayout },
    Local { data: ClientLayout, pace: Arc<Pace> },
}

impl WindowKeeps {
    /// The client's data directory, when it keeps one.
    const fn data(&self) -> Option<&ClientLayout> {
        match self {
            Self::Nothing => None,
            Self::Remote { data } | Self::Local { data, .. } => Some(data),
        }
    }

    /// The pace of a local match.
    const fn pace(&self) -> Option<&Arc<Pace>> {
        match self {
            Self::Nothing | Self::Remote { .. } => None,
            Self::Local { pace, .. } => Some(pace),
        }
    }
}

impl ClientModule {
    /// The capabilities a mode holds for the module to join its client: production's books for
    /// the panel and the action names, the items' for the shop and the inventory, a build's box,
    /// which only navigation tests, for the build preview, and the areas' reach for their discs.
    const fn needs(self) -> &'static [Capability] {
        match self {
            Self::AreaView => &[Capability::Areas],
            Self::ItemNames | Self::ShopPanel | Self::InventoryBar => &[Capability::Items],
            Self::ActionNames
            | Self::CommandPanel
            | Self::PowerBar
            | Self::PublicTimers
            | Self::GatherClick
            | Self::RallyClick => &[Capability::Production],
            Self::RepairClick => &[Capability::Production, Capability::Navigation],
            Self::UseClick => &[Capability::Interaction],
            Self::WeaponClips => &[Capability::Combat],
            Self::TopplePlays => &[Capability::Navigation],
            Self::ProducerDoors => &[Capability::Production],
            Self::ShotStandIns => &[Capability::Combat, Capability::Projectiles],
            Self::Fog => &[Capability::Vision],
            Self::LearnKeys | Self::PerkPanel => &[Capability::Progression],
            Self::BuildPreview => &[Capability::Production, Capability::Navigation],
            Self::UpgradeConflicts => &[Capability::Production, Capability::Stats],
            Self::Window
            | Self::LocalKeys
            | Self::Report
            | Self::VitalsOverlay
            | Self::ClientFiles
            | Self::View
            | Self::PlayerCamera
            | Self::UnitPicking
            | Self::UnitModels
            | Self::LookStates
            | Self::TagMarks
            | Self::TerrainView
            | Self::Minimap
            | Self::Effects
            | Self::GroundDecals
            | Self::WeatherFall
            | Self::ScreenFade
            | Self::SceneView
            | Self::Captions
            | Self::Sounds
            | Self::Hud
            | Self::ControlBar
            | Self::Chat
            | Self::Diplomacy
            | Self::Selecting
            | Self::ControlGroups
            | Self::SelectionKeys
            | Self::Orders
            | Self::WindowLayouts
            | Self::EndScreens => &[],
        }
    }

    /// Whether the module joins a window's end that keeps `keeps`: the local keys a local
    /// match's alone, the report chord's one that keeps a data directory, every other module any.
    const fn joins(self, keeps: &WindowKeeps) -> bool {
        match self {
            Self::LocalKeys => keeps.pace().is_some(),
            Self::Report => keeps.data().is_some(),
            Self::Window
            | Self::VitalsOverlay
            | Self::ClientFiles
            | Self::View
            | Self::ShotStandIns
            | Self::AreaView
            | Self::PlayerCamera
            | Self::UnitPicking
            | Self::UnitModels
            | Self::LookStates
            | Self::TagMarks
            | Self::WeaponClips
            | Self::ProducerDoors
            | Self::TerrainView
            | Self::Fog
            | Self::Minimap
            | Self::Effects
            | Self::GroundDecals
            | Self::WeatherFall
            | Self::ScreenFade
            | Self::SceneView
            | Self::Captions
            | Self::TopplePlays
            | Self::Sounds
            | Self::Hud
            | Self::ControlBar
            | Self::Chat
            | Self::Diplomacy
            | Self::Selecting
            | Self::ControlGroups
            | Self::SelectionKeys
            | Self::Orders
            | Self::GatherClick
            | Self::RepairClick
            | Self::UseClick
            | Self::RallyClick
            | Self::LearnKeys
            | Self::PerkPanel
            | Self::ItemNames
            | Self::ShopPanel
            | Self::InventoryBar
            | Self::ActionNames
            | Self::CommandPanel
            | Self::PowerBar
            | Self::PublicTimers
            | Self::UpgradeConflicts
            | Self::BuildPreview
            | Self::WindowLayouts
            | Self::EndScreens => true,
        }
    }

    /// The modules of the list that join a window's end that keeps `keeps`, in a mode of
    /// `capabilities`, in the list's order.
    fn of(keeps: &WindowKeeps, capabilities: CapabilitySet) -> impl Iterator<Item = Self> {
        Self::ALL.into_iter().filter(move |module| {
            module.joins(keeps)
                && module
                    .needs()
                    .iter()
                    .all(|&capability| capabilities.contains(capability))
        })
    }
}

impl ClientEnd {
    /// Adds the end to `app`: a bot's, with no window, or each module of the list that joins a
    /// window's end in the mode of `packages`, in the list's order, as Bevy builds its asset
    /// sources as its asset plugin is added, so the window's source goes first.
    pub(crate) fn add(self, app: &mut App, packages: &Arc<ModePackages>) {
        let (keeps, settings, mode_dir, camera, passes) = match self {
            Self::Bot => {
                app.add_plugins((
                    OneThreadPlugins,
                    TimePlugin,
                    StatesPlugin,
                    PacedRunnerPlugin,
                ));
                return;
            }
            Self::Window {
                keeps,
                settings,
                mode_dir,
                camera,
                passes,
            } => (keeps, settings, mode_dir, camera, passes),
        };
        let cx = WindowCx {
            packages,
            mode_dir: &mode_dir,
            keeps: &keeps,
            settings: &settings,
            camera: camera.as_ref(),
            passes,
        };
        let capabilities = packages.manifest().capabilities;
        for module in ClientModule::of(&keeps, capabilities) {
            module.add(app, &cx);
        }
    }
}

impl ClientModule {
    /// Adds the module's plugin to the window's end `app`, of `cx`.
    fn add(self, app: &mut App, cx: &WindowCx<'_>) {
        let packages = cx.packages;
        match self {
            Self::Window => {
                let loads = Arc::new(PackageLoads::default());
                let mode = packages.read();
                let source = PackageAssets::of(&mode, Arc::clone(&loads)).into_builder();
                app.register_asset_source(PackageAssets::NAME, source);
                // The window's close ends no app: the client leaves its match first
                // (08-sessions.md, A closed window leaves its match).
                let window = WindowPlugin {
                    primary_window: Some(Window {
                        title: "Campfire".to_owned(),
                        ..Window::default()
                    }),
                    exit_condition: ExitCondition::DontExit,
                    ..WindowPlugin::default()
                };
                app.add_plugins(DefaultPlugins.set(window).disable::<LogPlugin>());
                app.add_plugins((
                    WindowLeavePlugin,
                    WindowVitalsPlugin {
                        loads,
                        readers: PackageAssets::readers(&mode).collect(),
                        passes: cx.passes,
                    },
                ));
            }
            Self::LocalKeys => {
                assert!(
                    cx.keeps.pace().is_some(),
                    "the local keys join a local match alone"
                );
                app.add_plugins(LocalKeysPlugin);
            }
            Self::Report => {
                let data = (cx.keeps.data())
                    .expect("the report chord joins a window that keeps data alone");
                app.add_plugins(ReportPlugin {
                    data: data.clone(),
                    mode: packages.manifest().header.name.clone(),
                    mode_dir: cx.mode_dir.to_owned(),
                    map: packages.map_name().clone(),
                });
            }
            Self::VitalsOverlay => {
                app.add_plugins(VitalsOverlayPlugin);
            }
            Self::ClientFiles => {
                app.add_plugins(ClientFilesPlugin {
                    packages: Arc::clone(packages),
                    settings: cx.settings.clone(),
                });
            }
            Self::View => {
                app.add_plugins(ViewPlugin);
            }
            Self::ShotStandIns => {
                app.add_plugins(ShotStandInsPlugin);
            }
            Self::AreaView => {
                app.add_plugins(AreaViewPlugin);
            }
            // The camera answers a console's view, its screenshots and its moves.
            Self::PlayerCamera => {
                app.add_plugins((
                    PlayerCameraPlugin {
                        start: cx.camera.copied(),
                    },
                    ViewConsolePlugin,
                ));
            }
            Self::UnitPicking => {
                app.add_plugins(UnitPickingPlugin);
            }
            Self::UnitModels => {
                app.add_plugins(UnitModelsPlugin);
            }
            Self::LookStates => {
                app.add_plugins(LookStatesPlugin);
            }
            Self::TagMarks => {
                app.add_plugins(TagMarksPlugin);
            }
            Self::WeaponClips => {
                app.add_plugins(WeaponClipsPlugin);
            }
            Self::ProducerDoors => {
                app.add_plugins(ProducerDoorsPlugin);
            }
            Self::TerrainView => {
                app.add_plugins(TerrainViewPlugin);
            }
            Self::Fog => {
                app.add_plugins(FogPlugin);
            }
            Self::Minimap => {
                app.add_plugins(MinimapPlugin);
            }
            Self::Effects => {
                app.add_plugins(EffectsPlugin);
            }
            Self::GroundDecals => {
                app.add_plugins(GroundDecalsPlugin);
            }
            Self::WeatherFall => {
                app.add_plugins(WeatherFallPlugin);
            }
            Self::ScreenFade => {
                app.add_plugins(ScreenFadePlugin);
            }
            Self::SceneView => {
                app.add_plugins(SceneViewPlugin);
            }
            Self::Captions => {
                app.add_plugins(CaptionsPlugin);
            }
            Self::TopplePlays => {
                app.add_plugins(TopplePlaysPlugin);
            }
            Self::Sounds => {
                app.add_plugins(SoundsPlugin);
            }
            Self::Hud => {
                app.add_plugins(HudPlugin);
            }
            Self::ControlBar => {
                app.add_plugins(ControlBarPlugin);
            }
            Self::Chat => {
                app.add_plugins(ChatPlugin);
            }
            Self::Diplomacy => {
                app.add_plugins(DiplomacyPlugin);
            }
            Self::Selecting => {
                app.add_plugins(SelectingPlugin {
                    control: packages.data().players.control,
                });
            }
            Self::ControlGroups => {
                app.add_plugins(ControlGroupsPlugin);
            }
            Self::SelectionKeys => {
                app.add_plugins(SelectionKeysPlugin);
            }
            Self::Orders => {
                app.add_plugins(OrdersPlugin);
            }
            Self::GatherClick => {
                app.add_plugins(GatherClickPlugin);
            }
            Self::RepairClick => {
                app.add_plugins(RepairClickPlugin);
            }
            Self::UseClick => {
                app.add_plugins(UseClickPlugin);
            }
            Self::RallyClick => {
                app.add_plugins(RallyClickPlugin);
            }
            Self::LearnKeys => {
                app.add_plugins(LearnKeysPlugin);
            }
            Self::PerkPanel => {
                app.add_plugins(PerkPanelPlugin);
            }
            Self::ItemNames => {
                app.add_plugins(ItemNamesPlugin);
            }
            Self::ShopPanel => {
                app.add_plugins(ShopPanelPlugin);
            }
            Self::InventoryBar => {
                app.add_plugins(InventoryBarPlugin);
            }
            Self::ActionNames => {
                app.add_plugins(ActionNamesPlugin);
            }
            Self::CommandPanel => {
                app.add_plugins(CommandPanelPlugin);
            }
            Self::PowerBar => {
                app.add_plugins(PowerBarPlugin);
            }
            Self::PublicTimers => {
                app.add_plugins(PublicTimersPlugin);
            }
            Self::UpgradeConflicts => {
                app.add_plugins(UpgradeConflictsPlugin);
            }
            Self::BuildPreview => {
                app.add_plugins(BuildPreviewPlugin);
            }
            Self::WindowLayouts => {
                app.add_plugins(WindowLayoutsPlugin);
            }
            Self::EndScreens => {
                app.add_plugins(EndScreensPlugin);
            }
        }
    }
}

#[cfg(test)]
mod tests;
