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
        settings: &SettingsFile::default(),
        camera: None,
        passes: PassTimes::Timed,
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
        ClientModule::VitalsOverlay,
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
        ClientModule::GroundDecals,
        ClientModule::WeatherFall,
        ClientModule::ScreenFade,
        ClientModule::SceneView,
        ClientModule::Captions,
        ClientModule::Sounds,
        ClientModule::Hud,
        ClientModule::ControlBar,
        ClientModule::Chat,
        ClientModule::Diplomacy,
        ClientModule::Selecting,
        ClientModule::ControlGroups,
        ClientModule::SelectionKeys,
        ClientModule::Orders,
        ClientModule::WindowLayouts,
        ClientModule::EndScreens,
    ];
    assert_eq!(of(remote, &[]), core);
    // A local one adds its keys and the report chord, and a remote one that keeps a data
    // directory the chord alone; production alone adds its doors' looks, the gather and
    // rally clicks, the panel and its names, the public timers, the repair click and the
    // preview only with navigation, and its upgrades' conflicts only with stats; navigation its
    // felled drawings' falls; combat its deaths' keeps and its weapons' clips, and the shots' stand-ins only with projectiles; items the shop, the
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
        ClientModule::PublicTimers,
    ];
    assert_eq!(of(remote, &[Capability::Production]), with(&panel, remote));
    let topple = [ClientModule::TopplePlays];
    assert_eq!(of(remote, &[Capability::Navigation]), with(&topple, remote));
    let built = [Capability::Production, Capability::Navigation];
    let preview = [
        &panel[..],
        &topple[..],
        &[ClientModule::RepairClick, ClientModule::BuildPreview],
    ]
    .concat();
    assert_eq!(of(remote, &built), with(&preview, remote));
    let stats = [Capability::Production, Capability::Stats];
    let conflicts = [&panel[..], &[ClientModule::UpgradeConflicts]].concat();
    assert_eq!(of(remote, &stats), with(&conflicts, remote));
    let combat = [ClientModule::WeaponClips];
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
