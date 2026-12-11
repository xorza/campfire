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
use campfire_net::PacedRunnerPlugin;
use campfire_package::ModePackages;
use campfire_sim::Capability;

use crate::action_names::ActionNamesPlugin;
use crate::build_preview::BuildPreviewPlugin;
use crate::command_panel::CommandPanelPlugin;
use crate::command_panel::upgrade_conflicts::UpgradeConflictsPlugin;
use crate::control_groups::ControlGroupsPlugin;
use crate::gather_click::GatherClickPlugin;
use crate::hud::HudPlugin;
use crate::inventory_bar::InventoryBarPlugin;
use crate::item_names::ItemNamesPlugin;
use crate::learn_keys::LearnKeysPlugin;
use crate::local_keys::LocalKeysPlugin;
use crate::orders::OrdersPlugin;
use crate::perk_panel::PerkPanelPlugin;
use crate::pointer::unit_picking::UnitPickingPlugin;
use crate::power_bar::PowerBarPlugin;
use crate::rally_click::RallyClickPlugin;
use crate::repair_click::RepairClickPlugin;
use crate::report::ReportPlugin;
use crate::selecting::SelectingPlugin;
use crate::selection_keys::SelectionKeysPlugin;
use crate::shop_panel::ShopPanelPlugin;
use crate::use_click::UseClickPlugin;
use crate::view::ViewPlugin;
use crate::view::area_view::AreaViewPlugin;
use crate::view::client_data::ClientFilesPlugin;
use crate::view::effects::EffectsPlugin;
use crate::view::effects::death_keeps::DeathKeepsPlugin;
use crate::view::fog::FogPlugin;
use crate::view::look_states::LookStatesPlugin;
use crate::view::minimap::MinimapPlugin;
use crate::view::package_source::PackageAssets;
use crate::view::player_camera::PlayerCameraPlugin;
use crate::view::producer_doors::ProducerDoorsPlugin;
use crate::view::shot_stand_ins::ShotStandInsPlugin;
use crate::view::sounds::SoundsPlugin;
use crate::view::tag_marks::TagMarksPlugin;
use crate::view::terrain_view::TerrainViewPlugin;
use crate::view::unit_models::UnitModelsPlugin;
use crate::view::view_console::ViewConsolePlugin;
use crate::view::weapon_clips::WeaponClipsPlugin;
use crate::window_leave::WindowLeavePlugin;

/// A part of a window's end, one entry of the client's one list: the matches it joins, the
/// capabilities a mode holds for it, and the plugin it adds, so a client of any mode adds what the
/// mode's capabilities serve and no system takes a part of a capability the mode lacks
/// (02-engine-core.md, A client module list).
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumAll)]
pub(crate) enum ClientModule {
    /// The window, its renderer, and the packages' asset source.
    Window,
    /// The keys of a local match: its pause, its speed, its saves.
    LocalKeys,
    /// The report chord, of a window that keeps a data directory.
    Report,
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
    DeathKeeps,
    Sounds,
    Hud,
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
    UpgradeConflicts,
    BuildPreview,
}

/// The client's own end: a bot's, whose script the sim client plays, with no window, or a
/// window's, which draws the match, with what it keeps of the match, the directory of the mode
/// it plays, and a replayed report's camera, where the window's starts.
#[derive(Debug)]
pub(crate) enum ClientEnd {
    Bot,
    Window {
        keeps: WindowKeeps,
        mode_dir: PathBuf,
        camera: Option<ReportCamera>,
    },
}

/// What the modules of a window's end read as they add their plugins: the mode's packages and
/// directory, what the window keeps of its match, and a replayed report's camera.
#[derive(Debug)]
struct WindowCx<'a> {
    packages: &'a Arc<ModePackages>,
    mode_dir: &'a Path,
    keeps: &'a WindowKeeps,
    camera: Option<&'a ReportCamera>,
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
            | Self::GatherClick
            | Self::RallyClick => &[Capability::Production],
            Self::RepairClick => &[Capability::Production, Capability::Navigation],
            Self::UseClick => &[Capability::Interaction],
            Self::DeathKeeps | Self::WeaponClips => &[Capability::Combat],
            Self::ProducerDoors => &[Capability::Production],
            Self::ShotStandIns => &[Capability::Combat, Capability::Projectiles],
            Self::Fog => &[Capability::Vision],
            Self::LearnKeys | Self::PerkPanel => &[Capability::Progression],
            Self::BuildPreview => &[Capability::Production, Capability::Navigation],
            Self::UpgradeConflicts => &[Capability::Production, Capability::Stats],
            Self::Window
            | Self::LocalKeys
            | Self::Report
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
            | Self::Sounds
            | Self::Hud
            | Self::Selecting
            | Self::ControlGroups
            | Self::SelectionKeys
            | Self::Orders => &[],
        }
    }

    /// Whether the module joins a window's end that keeps `keeps`: the local keys a local
    /// match's alone, the report chord's one that keeps a data directory, every other module any.
    const fn joins(self, keeps: &WindowKeeps) -> bool {
        match self {
            Self::LocalKeys => keeps.pace().is_some(),
            Self::Report => keeps.data().is_some(),
            Self::Window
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
            | Self::DeathKeeps
            | Self::Sounds
            | Self::Hud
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
            | Self::UpgradeConflicts
            | Self::BuildPreview => true,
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
        let (keeps, mode_dir, camera) = match self {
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
                mode_dir,
                camera,
            } => (keeps, mode_dir, camera),
        };
        let cx = WindowCx {
            packages,
            mode_dir: &mode_dir,
            keeps: &keeps,
            camera: camera.as_ref(),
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
                let source = PackageAssets::of(packages).into_builder();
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
                app.add_plugins(WindowLeavePlugin);
            }
            Self::LocalKeys => {
                let pace = (cx.keeps.pace()).expect("the local keys join a local match alone");
                app.add_plugins(LocalKeysPlugin {
                    pace: Arc::clone(pace),
                });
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
            Self::ClientFiles => {
                app.add_plugins(ClientFilesPlugin {
                    packages: Arc::clone(packages),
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
            Self::DeathKeeps => {
                app.add_plugins(DeathKeepsPlugin);
            }
            Self::Sounds => {
                app.add_plugins(SoundsPlugin);
            }
            Self::Hud => {
                app.add_plugins(HudPlugin);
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
            Self::UpgradeConflicts => {
                app.add_plugins(UpgradeConflictsPlugin);
            }
            Self::BuildPreview => {
                app.add_plugins(BuildPreviewPlugin);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::schedule::Schedules;
    use campfire_test_packages::TestMode;

    use super::*;
    use crate::test_app;

    /// A client's data directory, which no test opens.
    fn data() -> ClientLayout {
        ClientLayout::at(PathBuf::from("client"))
    }

    /// What the window of a local match keeps.
    fn local() -> WindowKeeps {
        WindowKeeps::Local {
            data: data(),
            pace: Arc::new(Pace::default()),
        }
    }

    #[test]
    fn every_module_s_systems_take_no_conflicting_access() {
        // Bevy checks that a system's queries do not conflict as it initializes the system: each
        // schedule of a window's end with every module, its window's headless, initialized.
        let mut app = test_app::headless();
        test_app::add_match(&mut app);
        let packages = Arc::new(TestMode::Lane.packages());
        let cx = WindowCx {
            packages: &packages,
            mode_dir: &TestMode::Lane.dir(),
            keeps: &local(),
            camera: None,
        };
        for module in ClientModule::ALL {
            if module != ClientModule::Window {
                module.add(&mut app, &cx);
            }
        }
        app.finish();
        app.cleanup();
        let world = app.world_mut();
        let labels: Vec<_> = (world.resource::<Schedules>().iter())
            .map(|(_, schedule)| schedule.label())
            .collect();
        for label in labels {
            world.schedule_scope(label, |world, schedule| {
                schedule.initialize(world).unwrap();
            });
        }
    }

    #[test]
    fn a_window_adds_the_modules_whose_capabilities_its_mode_holds() {
        let (remote, local, kept) = (
            &WindowKeeps::Nothing,
            &local(),
            &WindowKeeps::Remote { data: data() },
        );
        let of = |keeps, capabilities: &[Capability]| {
            let set = (capabilities.iter()).fold(CapabilitySet::CORE, |set, &of| set.with(of));
            ClientModule::of(keeps, set).collect::<Vec<_>>()
        };
        // A remote window of no capability: the core's modules, in the list's order.
        let core = [
            ClientModule::Window,
            ClientModule::ClientFiles,
            ClientModule::View,
            ClientModule::PlayerCamera,
            ClientModule::UnitPicking,
            ClientModule::UnitModels,
            ClientModule::LookStates,
            ClientModule::TagMarks,
            ClientModule::TerrainView,
            ClientModule::Minimap,
            ClientModule::Effects,
            ClientModule::Sounds,
            ClientModule::Hud,
            ClientModule::Selecting,
            ClientModule::ControlGroups,
            ClientModule::SelectionKeys,
            ClientModule::Orders,
        ];
        assert_eq!(of(remote, &[]), core);
        // A local one adds its keys and the report chord, and a remote one that keeps a data
        // directory the chord alone; production alone adds its doors' looks, the gather and
        // rally clicks, the panel and its names, the repair click and the preview only with
        // navigation, and its upgrades' conflicts only with stats; combat its deaths' keeps and
        // its weapons' clips, and the shots' stand-ins only with projectiles; items the shop, the
        // inventory and their names; areas their discs; interaction the use click; progression
        // the learn keys.
        let with = |extra: &[ClientModule], keeps: &WindowKeeps| {
            let mut modules = core.to_vec();
            if matches!(keeps, WindowKeeps::Local { .. }) {
                modules.push(ClientModule::LocalKeys);
            }
            if !matches!(keeps, WindowKeeps::Nothing) {
                modules.push(ClientModule::Report);
            }
            modules.extend_from_slice(extra);
            modules.sort_by_key(|module| ClientModule::ALL.iter().position(|of| of == module));
            modules
        };
        assert_eq!(of(local, &[]), with(&[], local));
        assert_eq!(of(kept, &[]), with(&[], kept));
        let panel = [
            ClientModule::ProducerDoors,
            ClientModule::GatherClick,
            ClientModule::RallyClick,
            ClientModule::ActionNames,
            ClientModule::CommandPanel,
            ClientModule::PowerBar,
        ];
        assert_eq!(of(remote, &[Capability::Production]), with(&panel, remote));
        let built = [Capability::Production, Capability::Navigation];
        let preview = [
            &panel[..],
            &[ClientModule::RepairClick, ClientModule::BuildPreview],
        ]
        .concat();
        assert_eq!(of(remote, &built), with(&preview, remote));
        let stats = [Capability::Production, Capability::Stats];
        let conflicts = [&panel[..], &[ClientModule::UpgradeConflicts]].concat();
        assert_eq!(of(remote, &stats), with(&conflicts, remote));
        let combat = [ClientModule::WeaponClips, ClientModule::DeathKeeps];
        assert_eq!(of(remote, &[Capability::Combat]), with(&combat, remote));
        let shots = [Capability::Combat, Capability::Projectiles];
        let stand_ins = [&combat[..], &[ClientModule::ShotStandIns]].concat();
        assert_eq!(of(remote, &shots), with(&stand_ins, remote));
        let shop = [
            ClientModule::ItemNames,
            ClientModule::ShopPanel,
            ClientModule::InventoryBar,
        ];
        assert_eq!(of(remote, &[Capability::Items]), with(&shop, remote));
        let areas = [ClientModule::AreaView];
        assert_eq!(of(remote, &[Capability::Areas]), with(&areas, remote));
        let interaction = [ClientModule::UseClick];
        assert_eq!(
            of(remote, &[Capability::Interaction]),
            with(&interaction, remote)
        );
        let progression = [ClientModule::LearnKeys, ClientModule::PerkPanel];
        assert_eq!(
            of(remote, &[Capability::Progression]),
            with(&progression, remote)
        );
    }
}
