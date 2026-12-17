use bevy::ecs::message::Messages;
use bevy::image::Image;
use bevy::ui::InteractionDisabled;
use campfire_test_packages::TestMode;

use super::*;
use crate::shell::shell_binding::samples;
use crate::test_app;

/// The shell of the sample menu, of the lane mode's packages, its menu spawned and its buttons
/// bound.
fn shell() -> App {
    let mut app = test_app::view();
    app.init_asset::<Image>();
    app.add_message::<AppExit>();
    app.add_message::<WindowCloseRequested>();
    app.add_plugins((WindowLayoutsPlugin, ShellPlugin));
    let mode = TestMode::Lane.packages().read();
    let texts = Texts::new(&mode, &[]).unwrap();
    app.insert_resource(ShellMode { mode, texts });
    let binding = ShellBinding::bind(&samples::menu(), &samples::layout()).unwrap();
    app.insert_resource(ShellMenus(binding));
    app.update();
    app.update();
    app
}

/// The entity of the main menu's window at `place`.
fn window(app: &mut App, place: usize) -> Entity {
    let world = app.world_mut();
    let mut layouts = world.query_filtered::<&DrawnLayout, With<MainMenuRoot>>();
    layouts.single(world).unwrap().window(place)
}

/// Clicks the window at `place` with `button`.
fn click(app: &mut App, place: usize, button: PointerButton) {
    let entity = window(app, place);
    test_app::click(app, entity, button);
}

/// Whether the window at `place` shows, by its own visibility.
fn shown(app: &mut App, place: usize) -> bool {
    let entity = window(app, place);
    app.world().get::<Visibility>(entity) != Some(&Visibility::Hidden)
}

fn exits(app: &App) -> usize {
    app.world().resource::<Messages<AppExit>>().len()
}

#[test]
fn a_menus_buttons_show_its_drop_downs_and_its_exit_leaves() {
    let mut app = shell();
    // The main drop-down shows and the single player's starts hidden.
    let [main, single] = [1, 5];
    assert!(shown(&mut app, main));
    assert!(!shown(&mut app, single));
    // A secondary click does nothing; a primary one shows the single player's alone.
    click(&mut app, 2, PointerButton::Secondary);
    assert!(shown(&mut app, main));
    click(&mut app, 2, PointerButton::Primary);
    assert!(!shown(&mut app, main));
    assert!(shown(&mut app, single));
    // Its back shows the main one again.
    click(&mut app, 6, PointerButton::Primary);
    assert!(shown(&mut app, main));
    assert!(!shown(&mut app, single));
    // Credits, of no action, draws disabled, and a click on it does nothing.
    let credits = window(&mut app, 8);
    assert!(app.world().get::<InteractionDisabled>(credits).is_some());
    click(&mut app, 8, PointerButton::Primary);
    assert_eq!(exits(&app), 0);
    assert_eq!(
        *app.world().resource::<ShellScreen>(),
        ShellScreen::MainMenu
    );
    // Network opens the lobby, and Options the options menu, in the menu's place.
    click(&mut app, 9, PointerButton::Primary);
    assert_eq!(*app.world().resource::<ShellScreen>(), ShellScreen::Lobby);
    click(&mut app, 3, PointerButton::Primary);
    assert_eq!(*app.world().resource::<ShellScreen>(), ShellScreen::Options);
    app.update();
    let world = app.world_mut();
    let mut roots = world.query_filtered::<&Visibility, With<MainMenuRoot>>();
    assert_eq!(*roots.single(world).unwrap(), Visibility::Hidden);
    // Exit leaves.
    click(&mut app, 4, PointerButton::Primary);
    assert_eq!(exits(&app), 1);
}

#[test]
fn the_shell_leaves_as_its_window_is_closed() {
    let mut app = shell();
    let window = app.world_mut().spawn_empty().id();
    assert_eq!(exits(&app), 0);
    (app.world_mut()).write_message(WindowCloseRequested { window });
    app.update();
    assert_eq!(exits(&app), 1);
}
