use std::path::PathBuf;
use std::time::{Duration, Instant};

use bevy::app::AppExit;
use bevy::asset::AssetApp;
use bevy::ecs::query::With;
use bevy::image::Image;
use bevy::window::{PrimaryWindow, Window, WindowCloseRequested};
use bevy::winit::WinitSettings;
use campfire_package::Texts;

use super::*;
use crate::shell::ShellPlugin;
use crate::shell::match_process::MatchProcess;
use crate::shell::setup_binding::samples::mode;
use crate::shell::shell_binding::{self, ShellBinding};
use crate::shell::{MainMenuRoot, ShellMenus};
use crate::test_app;
use crate::window_layouts::WindowLayoutsPlugin;

/// The shell of the sample menu and the sample setup, of the skirmish mode's packages, its setup
/// opened by its menu's button, on the maps `arena`, `bay` and `wide`.
fn setup() -> App {
    let mut app = test_app::view();
    app.init_asset::<Image>();
    app.add_message::<AppExit>();
    app.add_message::<WindowCloseRequested>();
    app.init_resource::<WinitSettings>();
    let mode = mode();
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
    let binding = SetupBinding::sample();
    app.insert_resource(SetupState::new(&binding.fields, &binding.defaults));
    app.insert_resource(binding);
    app.insert_resource(ShellMaps::sample());
    app.insert_resource(MatchProgram::own().unwrap());
    app.insert_resource(ShellArgs {
        mode: PathBuf::from("mode"),
        data: PathBuf::from("data"),
    });
    app.add_plugins((WindowLayoutsPlugin, ShellPlugin, SetupScreenPlugin));
    app.update();
    app.update();
    let world = app.world_mut();
    let mut menus = world.query_filtered::<&DrawnLayout, With<MainMenuRoot>>();
    let skirmish = menus.single(world).unwrap().window(7);
    test_app::click(&mut app, skirmish, PointerButton::Primary);
    app.update();
    app
}

/// The entity of `root`'s layout.
fn root(app: &mut App, root: SetupRoot) -> Entity {
    let world = app.world_mut();
    let mut roots = world.query::<(Entity, &SetupRoot)>();
    let found = roots.iter(world).find(|(_, held)| **held == root);
    found.unwrap().0
}

/// The entity of the window that sets `control`.
fn window(app: &mut App, control: SetupControl) -> Entity {
    let world = app.world_mut();
    let mut controls = world.query::<(Entity, &SetupControl)>();
    let found = controls.iter(world).find(|(_, held)| **held == control);
    found.unwrap().0
}

fn click(app: &mut App, control: SetupControl) {
    let entity = window(app, control);
    test_app::click(app, entity, PointerButton::Primary);
    app.update();
}

fn shown(app: &App, entity: Entity) -> bool {
    app.world().get::<Visibility>(entity) != Some(&Visibility::Hidden)
}

fn disabled(app: &mut App, control: SetupControl) -> bool {
    let entity = window(app, control);
    app.world().get::<InteractionDisabled>(entity).is_some()
}

/// The text of the window `entity`.
fn line(app: &App, entity: Entity) -> String {
    let drawn = app.world().get::<DrawnWindow>(entity).unwrap();
    let text = app.world().get::<Text>(drawn.text().unwrap().entity);
    text.unwrap().0.clone()
}

/// The window at `place` of the setup's own layout.
fn placed(app: &mut App, place: fn(&SetupBinding) -> usize) -> Entity {
    let root = root(app, SetupRoot::Setup);
    let place = place(app.world().resource());
    app.world().get::<DrawnLayout>(root).unwrap().window(place)
}

fn state(app: &App) -> &SetupState {
    app.world().resource()
}

/// The control of the faction of the slot at `slot`, the setup's first pick.
const fn faction(slot: usize) -> SetupControl {
    SetupControl::Pick { slot, pick: 0 }
}

/// The control of the color of the slot at `slot`, the setup's second pick.
const fn color(slot: usize) -> SetupControl {
    SetupControl::Pick { slot, pick: 1 }
}

/// The rows of the list that sets `control`.
fn rows(app: &mut App, control: SetupControl) -> ListRows {
    let entity = window(app, control);
    app.world().get::<ListRows>(entity).unwrap().clone()
}

/// Has the player choose the row at `place` of the list that sets `control`.
fn choose(app: &mut App, control: SetupControl, place: usize) {
    let entity = window(app, control);
    app.world_mut().trigger(RowChosen { entity, place });
    app.update();
}

#[test]
fn the_setup_shows_what_it_opens_with_and_takes_each_choice() {
    let mut app = setup();
    let [setup, list] = [SetupRoot::Setup, SetupRoot::MapList].map(|of| root(&mut app, of));
    assert!(shown(&app, setup));
    assert!(!shown(&app, list));
    let name = placed(&mut app, |binding| binding.map_name);
    assert_eq!(line(&app, name), "arena (2)");
    // The second slot's box shows the first bot's row, chosen as the setup opens.
    let second = window(&mut app, SetupControl::Player(1));
    assert_eq!(line(&app, second), "Builder");
    // The third slot is open, so its pick and its team set nothing; the first two hold players.
    let picks = [0, 1, 2].map(|slot| disabled(&mut app, faction(slot)));
    assert_eq!(picks, [false, false, true]);
    assert!(disabled(&mut app, SetupControl::Team(2)));
    assert!(!disabled(&mut app, SetupControl::Begin));
    // A bot there plays, of a pick and a team; three players are more than the map's two starts.
    choose(&mut app, SetupControl::Player(2), 1);
    assert!(!disabled(&mut app, faction(2)));
    assert!(disabled(&mut app, SetupControl::Begin));
    choose(&mut app, faction(2), 2);
    choose(&mut app, SetupControl::Team(2), 1);
    choose(&mut app, SetupControl::Team(0), 2);
    choose(&mut app, SetupControl::Team(0), 0);
    choose(&mut app, SetupControl::Option(0), 1);
    let limit = window(&mut app, SetupControl::Option(1));
    app.world_mut().trigger(ValueChange {
        source: limit,
        value: true,
        is_final: true,
    });
    app.update();
    let slots = &state(&app).slots;
    assert_eq!((slots[2].picks[0], slots[2].team), (Some(1), Some(0)));
    assert_eq!(slots[0].team, None);
    assert_eq!(state(&app).options, [1, 1]);
    choose(&mut app, SetupControl::Player(2), 0);
    assert!(!disabled(&mut app, SetupControl::Begin));
    // Back shows the main menu again, the setup kept.
    click(&mut app, SetupControl::Back);
    assert!(!shown(&app, setup));
    assert_eq!(state(&app).options, [1, 1]);
    assert_eq!(
        *app.world().resource::<ShellScreen>(),
        ShellScreen::MainMenu
    );
    // A hosted setup's back goes back to the lobby, which opened it.
    let fields = app.world().resource::<SetupBinding>().fields.clone();
    (app.world_mut().resource_mut::<SetupState>()).open_to(&fields, SetupPlay::Host);
    *app.world_mut().resource_mut::<ShellScreen>() = ShellScreen::Setup { listed: None };
    app.update();
    click(&mut app, SetupControl::Back);
    assert_eq!(*app.world().resource::<ShellScreen>(), ShellScreen::Lobby);
}

#[test]
fn a_color_another_slot_holds_is_no_row_and_each_row_draws_in_its_color() {
    let mut app = setup();
    let row = |text: &str, color: Color| {
        ListRow::from([ListCell {
            text: text.to_owned(),
            color,
        }])
    };
    let [gold, red, blue] =
        [[221, 226, 13], [255, 0, 0], [67, 104, 254]].map(|[r, g, b]| Color::srgb_u8(r, g, b));
    // `???` of none, in white, then each color in its own.
    let any = row("???", Color::WHITE);
    let every = [
        any.clone(),
        row("Gold", gold),
        row("Red", red),
        row("Blue", blue),
    ];
    assert_eq!(
        rows(&mut app, color(0)),
        every.into_iter().collect::<ListRows>().chosen_at(0)
    );
    // The bot takes red, its third row: the player's slot no longer lists it.
    choose(&mut app, color(1), 2);
    assert_eq!(state(&app).slots[1].picks[1], Some(1));
    let left = [any.clone(), row("Gold", gold), row("Blue", blue)];
    assert_eq!(
        rows(&mut app, color(0)),
        left.into_iter().collect::<ListRows>().chosen_at(0)
    );
    // The player takes blue, the third row of what is left; the bot's lists blue no more, its
    // own red chosen.
    choose(&mut app, color(0), 2);
    assert_eq!(state(&app).slots[0].picks[1], Some(2));
    let bot = [any, row("Gold", gold), row("Red", red)];
    assert_eq!(
        rows(&mut app, color(1)),
        bot.into_iter().collect::<ListRows>().chosen_at(2)
    );
    // A faction is any slot's: both list both.
    assert_eq!(rows(&mut app, faction(0)), rows(&mut app, faction(1)));
}

#[test]
fn a_map_is_taken_from_its_list_and_its_starts_stand_on_its_picture() {
    let mut app = setup();
    let starts = [0, 1, 2].map(|at| window(&mut app, SetupControl::Start(at)));
    // The arena, a square, fits the preview of 200 by 100 as 100 by 100, 50 in; a start's
    // button, 20 by 10, centers on it: at a quarter, 50 + 25 − 10 and 25 − 5.
    let frame = |app: &App, entity: Entity| {
        let frame = app.world().get::<DrawnWindow>(entity).unwrap().frame();
        [frame.left, frame.top]
    };
    assert_eq!(frame(&app, starts[0]), [65.0, 20.0]);
    assert_eq!(frame(&app, starts[1]), [115.0, 70.0]);
    assert!(!shown(&app, starts[2]));
    // A click gives a start to the first slot, the next to the second, each numbered; a
    // secondary click frees one.
    click(&mut app, SetupControl::Start(1));
    click(&mut app, SetupControl::Start(0));
    assert_eq!(
        [line(&app, starts[0]), line(&app, starts[1])],
        ["2", "1"].map(str::to_owned)
    );
    test_app::click(&mut app, starts[1], PointerButton::Secondary);
    app.update();
    assert_eq!(line(&app, starts[1]), "");
    // The map list shows over the setup, which its windows cover, and which neither starts nor
    // leaves; its cancel keeps the map.
    let list = root(&mut app, SetupRoot::MapList);
    let covered = placed(&mut app, |binding| binding.covers[0]);
    click(&mut app, SetupControl::OpenMaps);
    assert!(shown(&app, list));
    assert!(!shown(&app, covered));
    assert!(disabled(&mut app, SetupControl::Begin));
    assert!(disabled(&mut app, SetupControl::Back));
    choose(&mut app, SetupControl::Maps, 2);
    click(&mut app, SetupControl::CancelMap);
    assert!(!shown(&app, list));
    assert!(shown(&app, covered));
    assert_eq!(state(&app).map, 0);
    assert_eq!(state(&app).slots[1].start, Some(0));
    // Its accept takes the selected one, whose starts no slot has picked: `wide`, 200 by 100,
    // fills the preview, its starts at its west edge, its middle and its east edge.
    click(&mut app, SetupControl::OpenMaps);
    choose(&mut app, SetupControl::Maps, 2);
    click(&mut app, SetupControl::AcceptMap);
    assert_eq!(state(&app).map, 2);
    assert_eq!(state(&app).slots[1].start, None);
    let name = placed(&mut app, |binding| binding.map_name);
    assert_eq!(line(&app, name), "wide (3)");
    assert!(shown(&app, starts[2]));
    let frames = starts.map(|start| frame(&app, start));
    assert_eq!(frames, [[-10.0, 45.0], [90.0, 45.0], [190.0, 45.0]]);
    // A double click on a row takes its map at once.
    click(&mut app, SetupControl::OpenMaps);
    let maps = window(&mut app, SetupControl::Maps);
    app.world_mut().trigger(RowTaken { entity: maps });
    app.update();
    assert!(!shown(&app, list));
}

#[test]
fn a_mode_s_map_of_a_preview_is_listed_by_its_name_and_its_players() {
    let mode = mode();
    let texts = Texts::new(&mode, &[]).unwrap();
    let maps = ShellMaps::of(&mode, &texts, mode.maps().unwrap()).unwrap();
    let shown: Vec<&str> = maps.iter().map(|map| map.shown.as_str()).collect();
    assert_eq!(shown, ["The Field (3)"]);
}

#[test]
fn a_match_takes_the_window_and_gives_it_back_as_it_ends() {
    let mut app = setup();
    let first = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    // The test's own program refuses the line, so the match ends at once, a failure the shell
    // outlives.
    click(&mut app, SetupControl::Begin);
    assert!(app.world().get_entity(first).is_err());
    let bound = Instant::now() + Duration::from_secs(10);
    while app.world().contains_resource::<MatchProcess>() {
        assert!(Instant::now() < bound, "the match ends");
        app.update();
    }
    let world = app.world_mut();
    let mut windows = world.query_filtered::<&Window, With<PrimaryWindow>>();
    assert_eq!(windows.iter(world).count(), 1);
    // The setup is as it was.
    assert_eq!(state(&app).slots[1].player, 1);
}
