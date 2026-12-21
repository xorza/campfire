use std::path::PathBuf;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use bevy::app::AppExit;
use bevy::asset::AssetApp;
use bevy::ecs::change_detection::Mut;
use bevy::ecs::entity::Entity;
use bevy::image::Image;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::text::EditableText;
use bevy::ui::widget::Text;
use bevy::window::WindowCloseRequested;
use bevy::winit::WinitSettings;
use campfire_common::DeclaredName;
use campfire_host::UnixClock;
use campfire_package::Texts;
use campfire_protocol::internals::TestKey;
use campfire_protocol::{Entropy, ListedSlot, ListingFields};
use campfire_relays::internals::TestRelay;
use campfire_store::internals::TestDir;
use campfire_test_packages::TestMode;
use clap::Parser;

use super::*;
use crate::command_line::{ClientJob, CommandLine, PlayedServer, RoleArg};
use crate::player_settings;
use crate::shell::lobby_binding::samples;
use crate::shell::lobby_listings::samples::{MODE, SIGNED_AT, event, fields};
use crate::shell::shell_binding::{self, ShellBinding};
use crate::shell::{MainMenuRoot, ShellMenus, ShellPlugin};
use crate::test_app;
use crate::window_layouts::WindowLayoutsPlugin;
use crate::window_layouts::drawn_window::DrawnWindow;

/// The shell of the sample menu and the sample lobby, of two columns, on the maps `arena`, `bay`
/// and `wide`, which reads no relay, its clock at `clock`, the player's key the test's first and
/// their settings written into `dir`, its lobby opened by its menu's button.
fn lobby(clock: &UnixClock, dir: &TestDir) -> App {
    lobby_of(clock, dir, Vec::new(), 1)
}

/// The shell of `lobby`, on `relays`, of the test's player `player`.
fn lobby_of(clock: &UnixClock, dir: &TestDir, relays: Vec<RelayUrl>, player: u8) -> App {
    let mut app = test_app::view();
    app.init_asset::<Image>();
    app.add_message::<AppExit>();
    app.add_message::<WindowCloseRequested>();
    app.add_message::<KeyboardInput>();
    app.init_resource::<WinitSettings>();
    let mode = TestMode::Lane.packages().read();
    let texts = Texts::new(&mode, &[]).unwrap();
    app.insert_resource(ShellMode { mode, texts });
    let menu = shell_binding::samples::menu();
    let menus = ShellBinding::bind(
        &menu,
        &shell_binding::samples::campaigns(),
        &shell_binding::samples::layout(),
    )
    .unwrap();
    app.insert_resource(ShellMenus(menus));
    let binding = LobbyBinding::bind(
        &samples::menu(),
        &samples::layout(&[60, 40]),
        samples::bots(),
    )
    .unwrap();
    app.insert_resource(binding);
    app.insert_resource(LobbyState::new(ShellLobbySetup {
        relays,
        mode: MODE,
        os: Os {
            clock: clock.clone(),
            entropy: Entropy::Fixed(3),
        },
        main: TestKey::client_signer(TestKey::of(player)),
    }));
    app.insert_resource(ShellSettings {
        file: SettingsFile::default(),
        data: dir.path("data"),
    });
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
    rows_of(app, LobbyControl::Sessions)
}

/// The rows of the list of `control`.
fn rows_of(app: &mut App, control: LobbyControl) -> ListRows {
    let list = window(app, control);
    app.world()
        .get::<ListRows>(list)
        .cloned()
        .unwrap_or_default()
}

/// The first cell's text of each row of the list of `control`.
fn texts(app: &mut App, control: LobbyControl) -> Vec<String> {
    let rows = rows_of(app, control);
    let texts = rows
        .iter()
        .map(|row| row.iter().next().unwrap().text.clone());
    texts.collect()
}

/// The name of the test's player `player`'s key.
fn key_name(player: u8) -> String {
    let key = MainKey::new(TestKey::public(&TestKey::of(player)).to_bytes());
    PlayerName::of_key(&key).to_string()
}

/// Writes Enter, pressed.
fn enter(app: &mut App) {
    app.world_mut().write_message(KeyboardInput {
        key_code: KeyCode::Enter,
        logical_key: Key::Enter,
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    });
}

/// Types `text` in the chat's entry, which holds the focus, and Enter, and runs a frame.
fn say(app: &mut App, text: &str) {
    let entry = app.world().resource::<LineEntry>().text;
    let world = app.world_mut();
    world
        .resource_mut::<InputFocus>()
        .set(entry, FocusCause::Navigated);
    world
        .get_mut::<EditableText>(entry)
        .unwrap()
        .editor_mut()
        .set_text(text);
    enter(app);
    app.update();
}

/// The chat entry's text.
fn line_entry(app: &App) -> String {
    let text = app.world().resource::<LineEntry>().text;
    app.world()
        .get::<EditableText>(text)
        .unwrap()
        .value()
        .to_string()
}

/// Runs a frame of each of `apps` until `done` holds of them, at most 10 s.
fn until(apps: &mut [&mut App], what: &str, mut done: impl FnMut(&mut [&mut App]) -> bool) {
    let bound = Instant::now() + Duration::from_secs(10);
    while !done(apps) {
        assert!(Instant::now() < bound, "{what}");
        for app in apps.iter_mut() {
            app.update();
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn state(app: &mut App) -> Mut<'_, LobbyState> {
    app.world_mut().resource_mut::<LobbyState>()
}

/// Gives the lobby `events`, as its reader would, and runs a frame.
fn read(app: &mut App, events: Vec<NostrEvent>) {
    state(app).read.extend(events);
    app.update();
}

/// The text the window of `control` shows.
fn text_of(app: &mut App, control: LobbyControl) -> String {
    let entity = window(app, control);
    let drawn = app.world().get::<DrawnWindow>(entity).unwrap();
    let text = drawn.text().unwrap().entity;
    app.world().get::<Text>(text).unwrap().0.clone()
}

/// What the lobby shows of the chosen session: whether its window shows, its host's and its
/// map's texts, and the last cell of each row of its players, white each.
#[derive(Debug, PartialEq, Eq)]
struct ShownSession {
    shown: bool,
    host: String,
    map: String,
    players: Vec<String>,
}

fn chosen_session(app: &mut App) -> ShownSession {
    let info = window(app, LobbyControl::Session);
    let shown = app.world().get::<Visibility>(info) != Some(&Visibility::Hidden);
    let rows = rows_of(app, LobbyControl::SessionPlayers);
    let players = (rows.iter())
        .map(|row| {
            let cells: Vec<&ListCell> = row.iter().collect();
            assert_eq!(cells.len(), 2);
            assert_eq!(cells[0].text, "");
            assert!(cells.iter().all(|cell| cell.color == Color::WHITE));
            cells[1].text.clone()
        })
        .collect();
    let host = text_of(app, LobbyControl::SessionHost);
    let map = text_of(app, LobbyControl::SessionMap);
    ShownSession {
        shown,
        host,
        map,
        players,
    }
}

/// The row of a session on `map` of `players` of 4 players, of `color`.
fn row(map: &str, players: u16, color: Color) -> ListRow {
    let cell = |text: String| ListCell { text, color };
    ListRow::from([cell(map.to_owned()), cell(format!("{players}/4"))])
}

#[test]
fn the_lobby_lists_its_modes_sessions_the_joinable_first_and_keeps_the_chosen_one() {
    let clock = UnixClock::manual(SIGNED_AT);
    let dir = TestDir::new();
    let mut app = lobby(&clock, &dir);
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
    assert!(!chosen_session(&mut app).shown);
    // Four sessions of the shell's maps, and one of a map it lacks, which it lists not; the
    // first of a bot, a player who set no name and Kassad.
    let playing = ListingFields {
        phase: ListingPhase::Playing,
        ..fields(3, "arena", 0)
    };
    let main = |player: u8| MainKey::new(TestKey::public(&TestKey::of(player)).to_bytes());
    let bot = |player_slot, name: &str| ListedSlot {
        player_slot,
        holder: SlotHolder::Bot {
            name: Some(DeclaredName::new(name).unwrap()),
        },
    };
    let player = |player_slot, key, name: Option<&str>| ListedSlot {
        player_slot,
        holder: SlotHolder::Player {
            main: main(key),
            name: name.map(|name| PlayerName::new(name).unwrap()),
        },
    };
    let roster = vec![
        bot(0, "hard"),
        player(1, 3, None),
        player(2, 4, Some("Kassad")),
    ];
    let wide = ListingFields {
        roster: roster.clone(),
        ..fields(1, "wide", 1)
    };
    read(
        &mut app,
        vec![
            event(1, &wide, SIGNED_AT),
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
    // The session shows its host, its first player, by their key's name; its map; and its
    // players by their slots, the bot by its row's text.
    let expected = ShownSession {
        shown: true,
        host: key_name(3),
        map: "wide (3)".to_owned(),
        players: vec!["Hard Bot".to_owned(), key_name(3), "Kassad".to_owned()],
    };
    assert_eq!(chosen_session(&mut app), expected);
    // A bot the setup offers no row of shows in no row.
    let full = ListingFields {
        roster: [roster, vec![bot(3, "walk")]].concat(),
        ..fields(1, "wide", 0)
    };
    read(&mut app, vec![event(1, &full, SIGNED_AT + 1)]);
    assert_eq!(chosen_session(&mut app), expected);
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
    assert!(!chosen_session(&mut app).shown);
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
    // Host opens the shell's setup to host a session, every slot but the player's own open.
    let binding = SetupBinding::sample();
    app.insert_resource(SetupState::new(&binding.fields, &binding.defaults));
    app.insert_resource(binding);
    *app.world_mut().resource_mut::<ShellScreen>() = ShellScreen::Lobby;
    app.update();
    click(&mut app, LobbyControl::Host);
    assert_eq!(
        *app.world().resource::<ShellScreen>(),
        ShellScreen::Setup { listed: None }
    );
    let setup = app.world().resource::<SetupState>();
    assert_eq!(setup.play(), SetupPlay::Host);
    let players: Vec<usize> = setup.slots.iter().map(|slot| slot.player).collect();
    assert_eq!(players, [0, 0, 0]);
}

#[test]
fn the_join_plays_the_chosen_session_by_the_players_key() {
    let clock = UnixClock::manual(SIGNED_AT);
    let dir = TestDir::new();
    let mut app = lobby(&clock, &dir);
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
    // The test's own program refuses the line, so the match ends at once, held through its first
    // frame alone, the click's, and the lobby reads again after it.
    let join = window(&mut app, LobbyControl::Join);
    test_app::click(&mut app, join, PointerButton::Primary);
    assert!(app.world().contains_resource::<MatchProcess>());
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

/// The entity of the name entry's text, and its text.
fn name_entry(app: &App) -> (Entity, String) {
    let text = app.world().resource::<NameEntry>().text;
    let value = app.world().get::<EditableText>(text).unwrap().value();
    (text, value.to_string())
}

/// Types `text` over the name entry's, which holds the focus for a frame.
fn type_name(app: &mut App, text: &str) {
    let (entry, _) = name_entry(app);
    let world = app.world_mut();
    world
        .resource_mut::<InputFocus>()
        .set(entry, FocusCause::Navigated);
    world
        .get_mut::<EditableText>(entry)
        .unwrap()
        .editor_mut()
        .set_text(text);
    app.update();
}

/// The name the data directory's settings hold.
fn written(dir: &TestDir) -> Option<String> {
    let settings = player_settings::read(&ClientLayout::at(dir.path("data")));
    settings.name().map(ToString::to_string)
}

#[test]
fn the_name_entry_shows_the_player_s_name_and_takes_it_on_enter_or_as_it_leaves() {
    let clock = UnixClock::manual(SIGNED_AT);
    let dir = TestDir::new();
    let mut app = lobby(&clock, &dir);
    // A player of no name shows as their key's npub's start.
    let key_name = PlayerName::new(&key_name(1)).unwrap();
    assert_eq!(name_entry(&app).1, key_name.as_str());
    // Enter takes the name, trimmed, writes it and leaves the entry.
    type_name(&mut app, "  Kassad ");
    enter(&mut app);
    app.update();
    assert_eq!(name_entry(&app).1, "Kassad");
    assert_eq!(app.world().resource::<InputFocus>().get(), None);
    assert_eq!(written(&dir).as_deref(), Some("Kassad"));
    // A loss of the focus takes it too; one of a control character is refused, the name kept.
    type_name(&mut app, "Brawne");
    app.world_mut().resource_mut::<InputFocus>().clear();
    app.update();
    assert_eq!(written(&dir).as_deref(), Some("Brawne"));
    type_name(&mut app, "a\u{7}b");
    app.world_mut().resource_mut::<InputFocus>().clear();
    app.update();
    assert_eq!(name_entry(&app).1, "Brawne");
    assert_eq!(written(&dir).as_deref(), Some("Brawne"));
    // The key's own name, typed, is no name of the player's own.
    type_name(&mut app, key_name.as_str());
    app.world_mut().resource_mut::<InputFocus>().clear();
    app.update();
    assert_eq!(written(&dir), None);
    // Clear empties the entry and takes the key's name.
    type_name(&mut app, "Lamia");
    app.world_mut().resource_mut::<InputFocus>().clear();
    app.update();
    assert_eq!(written(&dir).as_deref(), Some("Lamia"));
    click(&mut app, LobbyControl::ClearName);
    assert_eq!(name_entry(&app).1, "");
    assert_eq!(written(&dir), None);
    let settings = &app.world().resource::<ShellSettings>().file;
    assert_eq!(
        app.world().resource::<LobbyState>().name(settings),
        key_name
    );
}

#[test]
fn the_lobby_checks_its_most_events_a_frame_whatever_their_kind() {
    let clock = UnixClock::manual(SIGNED_AT);
    let dir = TestDir::new();
    let mut app = lobby(&clock, &dir);
    // A presence, a line, 18 listings of the map `bay` and a line of another player: a frame
    // checks the first 16, of which 14 listings, and the next the rest, so the lines show in the
    // order they came.
    let other = TestKey::client_signer(TestKey::of(2));
    let here = PresenceFields {
        mode: MODE,
        state: PresenceState::Here,
        name: Some(PlayerName::new("Brawne").unwrap()),
    };
    let line = |signer: &Signer, text: &str| {
        let text = ChatText::new(text).unwrap();
        LobbyLine::sign(signer, MODE, &text, SIGNED_AT)
            .event()
            .clone()
    };
    let mut events = vec![
        LobbyPresence::sign(&other, &here, SIGNED_AT)
            .event()
            .clone(),
        line(&other, "gl"),
    ];
    events.extend((0..18).map(|session| event(1, &fields(session, "bay", 1), SIGNED_AT)));
    events.push(line(&TestKey::client_signer(TestKey::of(3)), "hf"));
    read(&mut app, events);
    assert_eq!(state(&mut app).read.len(), 5);
    assert_eq!(rows(&mut app).len(), 14);
    let mut players = vec!["Brawne".to_owned(), key_name(1)];
    players.sort_unstable();
    assert_eq!(texts(&mut app, LobbyControl::Players), players);
    assert_eq!(texts(&mut app, LobbyControl::Lines), ["[Brawne] gl"]);
    app.update();
    assert_eq!(state(&mut app).read.len(), 0);
    assert_eq!(rows(&mut app).len(), 18);
    let hf = format!("[{}] hf", key_name(3));
    assert_eq!(
        texts(&mut app, LobbyControl::Lines),
        ["[Brawne] gl", hf.as_str()]
    );
}

#[test]
fn two_lobbies_on_a_relay_see_each_other_s_players_names_and_lines() {
    let relay = TestRelay::start();
    let now = (SystemTime::now().duration_since(UNIX_EPOCH))
        .unwrap()
        .as_secs();
    let clock = UnixClock::manual(now);
    let (dir_a, dir_b) = (TestDir::new(), TestDir::new());
    let mut a = lobby_of(&clock, &dir_a, vec![relay.url().clone()], 1);
    let mut b = lobby_of(&clock, &dir_b, vec![relay.url().clone()], 2);
    // Each lists both, by their keys' names.
    let mut both = vec![key_name(1), key_name(2)];
    both.sort_unstable();
    until(
        &mut [&mut a, &mut b],
        "each lobby sees both players",
        |apps| (apps.iter_mut()).all(|app| texts(app, LobbyControl::Players) == both),
    );
    // A's line shows at once in A, its entry emptied, and soon in B; a second at once is paced
    // out, kept in the entry.
    say(&mut a, " gg ");
    let line = format!("[{}] gg", key_name(1));
    assert_eq!(
        texts(&mut a, LobbyControl::Lines),
        std::slice::from_ref(&line)
    );
    assert_eq!(line_entry(&a), "");
    say(&mut a, "again");
    assert_eq!(line_entry(&a), "again");
    until(&mut [&mut a, &mut b], "B hears A's line", |apps| {
        texts(apps[1], LobbyControl::Lines) == std::slice::from_ref(&line)
    });
    // A takes a name, which their next second's presence says: B lists it, and shows their line
    // by it.
    type_name(&mut a, "Kassad");
    enter(&mut a);
    a.update();
    clock.set(now + 1);
    let mut renamed = vec!["Kassad".to_owned(), key_name(2)];
    renamed.sort_unstable();
    until(&mut [&mut a, &mut b], "B sees A's name", |apps| {
        texts(apps[1], LobbyControl::Players) == renamed
            && texts(apps[1], LobbyControl::Lines) == ["[Kassad] gg"]
    });
    // A leaves the lobby, and B lists A no more.
    click(&mut a, LobbyControl::Back);
    until(&mut [&mut a, &mut b], "B sees A leave", |apps| {
        texts(apps[1], LobbyControl::Players) == [key_name(2)]
    });
}
