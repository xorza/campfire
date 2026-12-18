use std::path::PathBuf;
use std::time::Duration;

use bevy::ecs::message::Messages;
use bevy::image::Image;
use bevy::ui::InteractionDisabled;
use bevy::window::{PrimaryWindow, Window};
use bevy::winit::{UpdateMode, WinitSettings};
use campfire_mode::OptionValue;
use campfire_test_packages::TestMode;
use campfire_values::Scalar;

use super::*;
use crate::shell::campaign_run::CampaignRun;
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
    let binding =
        ShellBinding::bind(&samples::menu(), &samples::campaigns(), &samples::layout()).unwrap();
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

#[test]
fn a_campaigns_button_picks_it_and_shows_its_levels() {
    let mut app = shell();
    let mode = TestMode::Skirmish.packages().read();
    let hard = OptionValue {
        name: samples::name("difficulty"),
        value: Scalar::Int(2),
    };
    let plays = std::slice::from_ref(&hard);
    let maps = mode.maps().unwrap();
    let campaigns = ShellCampaigns::of(&samples::campaigns(), plays, &maps, mode.data());
    app.insert_resource(campaigns.unwrap());
    // `usa`, in the single player's drop-down, shows the levels' alone and picks `usa`.
    let [main, single, levels, usa] = [1, 5, 11, 10];
    click(&mut app, 2, PointerButton::Primary);
    assert!(shown(&mut app, single));
    assert!(!shown(&mut app, levels));
    click(&mut app, usa, PointerButton::Secondary);
    assert_eq!(
        app.world().resource::<ShellCampaigns>().run(hard.clone()),
        None
    );
    click(&mut app, usa, PointerButton::Primary);
    assert!(shown(&mut app, levels));
    assert!(!shown(&mut app, single));
    assert!(!shown(&mut app, main));
    let missions = samples::campaigns()[1].missions.clone();
    assert_eq!(
        app.world().resource::<ShellCampaigns>().run(hard.clone()),
        Some(CampaignRun::new(missions, hard))
    );
}

#[test]
fn a_match_that_ended_before_its_first_frame_is_held_through_it() {
    let mut app = shell();
    app.init_resource::<WinitSettings>();
    app.insert_resource(ShellArgs {
        mode: PathBuf::from("mode"),
        data: PathBuf::from("data"),
    });
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    // The test's own program refuses the line, and is gone before the shell's next frame.
    let program = MatchProgram::own().unwrap();
    let mut played = program.play(vec!["--no-such-flag".into()]).unwrap();
    played.wait();
    app.insert_resource(program);
    app.insert_resource(played);
    let windows = |app: &mut App| {
        let world = app.world_mut();
        let mut windows = world.query_filtered::<(), With<PrimaryWindow>>();
        windows.iter(world).count()
    };
    let wake = |app: &App| app.world().resource::<WinitSettings>().focused_mode;
    app.update();
    assert!(app.world().contains_resource::<MatchProcess>());
    assert_eq!(windows(&mut app), 0);
    let waiting = UpdateMode::reactive_low_power(Duration::from_millis(50));
    assert_eq!(wake(&app), waiting);
    app.update();
    assert!(!app.world().contains_resource::<MatchProcess>());
    assert_eq!(windows(&mut app), 1);
    assert_eq!(wake(&app), WinitSettings::default().focused_mode);
}
