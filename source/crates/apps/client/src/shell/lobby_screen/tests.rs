use std::path::PathBuf;
use std::time::{Duration, Instant};

use bevy::app::AppExit;
use bevy::asset::AssetApp;
use bevy::ecs::change_detection::Mut;
use bevy::ecs::entity::Entity;
use bevy::image::Image;
use bevy::window::WindowCloseRequested;
use bevy::winit::WinitSettings;
use campfire_package::Texts;
use campfire_protocol::ListingFields;
use campfire_test_packages::TestMode;
use clap::Parser;

use super::*;
use crate::command_line::{ClientJob, CommandLine, PlayedServer, RoleArg};
use crate::shell::lobby_binding::samples;
use crate::shell::lobby_listings::samples::{MODE, SIGNED_AT, event, fields};
use crate::shell::shell_binding::{self, ShellBinding};
use crate::shell::{MainMenuRoot, ShellMenus, ShellPlugin};
use crate::test_app;
use crate::window_layouts::WindowLayoutsPlugin;

/// The shell of the sample menu and the sample lobby, of two columns, on the maps `arena`, `bay`
/// and `wide`, which reads no relay, its clock at `clock`, its lobby opened by its menu's button.
fn lobby(clock: &UnixClock) -> App {
    let mut app = test_app::view();
    app.init_asset::<Image>();
    app.add_message::<AppExit>();
    app.add_message::<WindowCloseRequested>();
    app.init_resource::<WinitSettings>();
    let mode = TestMode::Lane.packages().read();
    let texts = Texts::new(&mode, &[]).unwrap();
    app.insert_resource(ShellMode { mode, texts });
    let menu = shell_binding::samples::menu();
    let menus = ShellBinding::bind(&menu, &shell_binding::samples::layout()).unwrap();
    app.insert_resource(ShellMenus(menus));
    let binding = LobbyBinding::bind(&samples::menu(), &samples::layout(&[60, 40])).unwrap();
    app.insert_resource(binding);
    app.insert_resource(LobbyState::new(Vec::new(), MODE, clock.clone()));
    app.insert_resource(ShellMaps::sample());
    app.insert_resource(MatchProgram::own().unwrap());
    app.insert_resource(ShellArgs {
        mode: PathBuf::from("mode"),
        data: PathBuf::from("data"),
    });
    app.add_plugins((WindowLayoutsPlugin, ShellPlugin, LobbyScreenPlugin));
    app.update();
    app.update();
    let world = app.world_mut();
    let mut menus = world.query_filtered::<&DrawnLayout, With<MainMenuRoot>>();
    let network = menus.single(world).unwrap().window(9);
    test_app::click(&mut app, network, PointerButton::Primary);
    app.update();
    app
}

/// The entity of the window of `control`.
fn window(app: &mut App, control: LobbyControl) -> Entity {
    let world = app.world_mut();
    let mut controls = world.query::<(Entity, &LobbyControl)>();
    let found = controls.iter(world).find(|(_, held)| **held == control);
    found.unwrap().0
}

fn click(app: &mut App, control: LobbyControl) {
    let entity = window(app, control);
    test_app::click(app, entity, PointerButton::Primary);
    app.update();
}

fn join_disabled(app: &mut App) -> bool {
    let join = window(app, LobbyControl::Join);
    app.world().get::<InteractionDisabled>(join).is_some()
}

fn rows(app: &mut App) -> ListRows {
    let list = window(app, LobbyControl::Sessions);
    app.world()
        .get::<ListRows>(list)
        .cloned()
        .unwrap_or_default()
}

fn state(app: &mut App) -> Mut<'_, LobbyState> {
    app.world_mut().resource_mut::<LobbyState>()
}

/// Gives the lobby `events`, as its reader would, and runs a frame.
fn read(app: &mut App, events: Vec<NostrEvent>) {
    state(app).read.extend(events);
    app.update();
}

/// The row of a session on `map` of `players` of 4 players, of `color`.
fn row(map: &str, players: u16, color: Color) -> ListRow {
    let cell = |text: String| ListCell { text, color };
    ListRow::from([cell(map.to_owned()), cell(format!("{players}/4"))])
}

#[test]
fn the_lobby_lists_its_modes_sessions_the_joinable_first_and_keeps_the_chosen_one() {
    let clock = UnixClock::manual(SIGNED_AT);
    let mut app = lobby(&clock);
    let shown = |app: &mut App| {
        let world = app.world_mut();
        let mut roots = world.query_filtered::<&Visibility, With<LobbyRoot>>();
        *roots.single(world).unwrap() != Visibility::Hidden
    };
    assert_eq!(*app.world().resource::<ShellScreen>(), ShellScreen::Lobby);
    assert!(shown(&mut app));
    assert!(state(&mut app).reader.is_some());
    assert_eq!(rows(&mut app), ListRows::default());
    assert!(join_disabled(&mut app));
    // Four sessions of the shell's maps, and one of a map it lacks, which it lists not.
    let playing = ListingFields {
        phase: ListingPhase::Playing,
        ..fields(3, "arena", 0)
    };
    read(
        &mut app,
        vec![
            event(1, &fields(1, "wide", 1), SIGNED_AT),
            event(1, &fields(2, "bay", 0), SIGNED_AT),
            event(2, &playing, SIGNED_AT),
            event(2, &fields(4, "bay", 2), SIGNED_AT),
            event(2, &fields(5, "lake", 2), SIGNED_AT),
        ],
    );
    // The sessions a player may take a slot of come first, white, then the playing and the full,
    // grey, each by its map's shown name.
    let grey = UNJOINABLE;
    let listed = [
        row("bay (2)", 2, Color::WHITE),
        row("wide (3)", 3, Color::WHITE),
        row("arena (2)", 4, grey),
        row("bay (2)", 4, grey),
    ];
    assert_eq!(rows(&mut app), ListRows::from(listed.clone()));
    assert!(join_disabled(&mut app));
    // The chosen session enables the join, and stays chosen as a newer listing, full, moves it.
    let list = window(&mut app, LobbyControl::Sessions);
    app.world_mut().trigger(RowChosen {
        entity: list,
        place: 1,
    });
    app.update();
    assert!(!join_disabled(&mut app));
    read(
        &mut app,
        vec![event(1, &fields(1, "wide", 0), SIGNED_AT + 1)],
    );
    let moved = [
        listed[0].clone(),
        listed[2].clone(),
        listed[3].clone(),
        row("wide (3)", 4, grey),
    ];
    assert_eq!(rows(&mut app), ListRows::from(moved).chosen_at(3));
    assert!(!join_disabled(&mut app));
    // Its session ended, the chosen session is listed no more, and the join is disabled.
    let ended = ListingFields {
        phase: ListingPhase::Ended,
        ..fields(1, "wide", 0)
    };
    read(&mut app, vec![event(1, &ended, SIGNED_AT + 2)]);
    assert_eq!(
        rows(&mut app),
        ListRows::from([0, 2, 3].map(|at| listed[at].clone()))
    );
    assert!(join_disabled(&mut app));
    assert_eq!(state(&mut app).chosen, None);
    // A lifetime after they were signed, the others' listings expired.
    clock.set(SIGNED_AT + ServerListing::LIFETIME_S);
    app.update();
    assert_eq!(rows(&mut app), ListRows::default());
    // Back goes back to the main menu, and the lobby's reader closes.
    click(&mut app, LobbyControl::Back);
    assert_eq!(
        *app.world().resource::<ShellScreen>(),
        ShellScreen::MainMenu
    );
    app.update();
    assert!(!shown(&mut app));
    assert!(state(&mut app).reader.is_none());
}

#[test]
fn the_join_plays_the_chosen_session_by_the_players_key() {
    let clock = UnixClock::manual(SIGNED_AT);
    let mut app = lobby(&clock);
    read(&mut app, vec![event(1, &fields(1, "bay", 1), SIGNED_AT)]);
    // A disabled join, of no session chosen, plays nothing.
    click(&mut app, LobbyControl::Join);
    assert!(!app.world().contains_resource::<MatchProcess>());
    let list = window(&mut app, LobbyControl::Sessions);
    app.world_mut().trigger(RowChosen {
        entity: list,
        place: 0,
    });
    app.update();
    // The test's own program refuses the line, so the match ends at once, and the lobby reads
    // again.
    click(&mut app, LobbyControl::Join);
    assert!(app.world().contains_resource::<MatchProcess>());
    app.update();
    assert!(state(&mut app).reader.is_none());
    let bound = Instant::now() + Duration::from_secs(10);
    while app.world().contains_resource::<MatchProcess>() {
        assert!(Instant::now() < bound, "the match ends");
        app.update();
    }
    app.update();
    assert!(state(&mut app).reader.is_some());
    // The line joins the listed server as the player of the shell's data directory, by its key
    // there.
    let state = app.world().resource::<LobbyState>();
    let listing = state.listings.listed().next().unwrap();
    let shell = app.world().resource::<ShellArgs>();
    let line = join_line(listing, shell);
    let line = CommandLine::try_parse_from([OsString::from("client")].into_iter().chain(line));
    let Ok(ClientJob::Session(args)) = ClientJob::try_from(line.unwrap()) else {
        panic!("the line starts a session");
    };
    assert_eq!(args.role, RoleArg::Play);
    assert_eq!(args.key, Some(PathBuf::from("data/player.nsec")));
    assert_eq!(args.mode, PathBuf::from("mode"));
    assert_eq!(args.map.unwrap().as_str(), "bay");
    let PlayedServer::Remote {
        address,
        tls_key,
        key,
        tick_hz,
        data,
    } = args.server
    else {
        panic!("the server is remote");
    };
    let fields = listing.fields();
    assert_eq!(address.to_string(), "127.0.0.1:7001");
    assert_eq!(
        (tls_key, key, tick_hz),
        (fields.tls_key, *listing.server_key(), fields.tick_hz)
    );
    assert_eq!(data, Some(PathBuf::from("data")));
}
