use bevy::app::AppExit;
use bevy::asset::AssetApp;
use bevy::ecs::entity::Entity;
use bevy::image::Image;
use bevy::window::WindowCloseRequested;
use campfire_client_files::PlayerSetting;
use campfire_host::ClientLayout;
use campfire_package::Texts;
use campfire_store::internals::TestDir;
use campfire_test_packages::TestMode;

use super::*;
use crate::player_settings;
use crate::shell::options_binding::samples;
use crate::shell::shell_binding::{self, ShellBinding};
use crate::shell::{MainMenuRoot, ShellMenus, ShellPlugin};
use crate::test_app;
use crate::window_layouts::WindowLayoutsPlugin;

/// The shell of the sample menu and the sample options, of the lane mode's packages, whose
/// data directory's settings hold half the sounds' own.
fn shell(dir: &TestDir) -> App {
    let mut app = test_app::view();
    app.init_asset::<Image>();
    app.add_message::<AppExit>();
    app.add_message::<WindowCloseRequested>();
    let mode = TestMode::Lane.packages().read();
    let texts = Texts::new(&mode, &[]).unwrap();
    app.insert_resource(ShellMode { mode, texts });
    let menus = ShellBinding::bind(
        &shell_binding::samples::menu(),
        &shell_binding::samples::campaigns(),
        &shell_binding::samples::layout(),
    );
    app.insert_resource(ShellMenus(menus.unwrap()));
    let binding = OptionsBinding::bind(&samples::menu(), &samples::layout()).unwrap();
    app.insert_resource(binding);
    let mut file = SettingsFile::default();
    file.set(PlayerSetting::Sounds, 0.5).unwrap();
    let data = dir.path("data");
    player_settings::write(&data, &file).unwrap();
    let file = player_settings::read(&ClientLayout::at(data.clone()));
    app.insert_resource(ShellSettings { file, data });
    app.add_plugins((WindowLayoutsPlugin, ShellPlugin, OptionsScreenPlugin));
    app.update();
    app.update();
    app
}

/// The entity of the window at `place` of the layout under the root marked `R`.
fn window<R: Component>(app: &mut App, place: usize) -> Entity {
    let world = app.world_mut();
    let mut layouts = world.query_filtered::<&DrawnLayout, With<R>>();
    layouts.single(world).unwrap().window(place)
}

fn click<R: Component>(app: &mut App, place: usize) {
    let entity = window::<R>(app, place);
    test_app::click(app, entity, PointerButton::Primary);
    app.update();
}

fn shown<R: Component>(app: &mut App) -> bool {
    let world = app.world_mut();
    let mut roots = world.query_filtered::<&Visibility, With<R>>();
    *roots.single(world).unwrap() != Visibility::Hidden
}

/// The values of the sounds' and the scroll's sliders.
fn values(app: &mut App) -> [f32; 2] {
    [1, 2].map(|place| {
        let slider = window::<OptionsRoot>(app, place);
        app.world().get::<SliderValue>(slider).unwrap().0
    })
}

fn slide(app: &mut App, place: usize, value: f32) {
    let slider = window::<OptionsRoot>(app, place);
    app.world_mut()
        .entity_mut(slider)
        .insert(SliderValue(value));
}

fn written(dir: &TestDir) -> SettingsFile {
    player_settings::read(&ClientLayout::at(dir.path("data")))
}

#[test]
fn the_options_show_the_settings_and_their_accept_alone_writes_what_the_sliders_set() {
    let dir = TestDir::new();
    let mut app = shell(&dir);
    assert!(shown::<MainMenuRoot>(&mut app));
    assert!(!shown::<OptionsRoot>(&mut app));
    // The main menu's options button opens the menu in its place, its sliders at half the
    // sounds' own 80 and the scroll's own 50.
    click::<MainMenuRoot>(&mut app, 3);
    assert_eq!(*app.world().resource::<ShellScreen>(), ShellScreen::Options);
    assert!(!shown::<MainMenuRoot>(&mut app));
    assert!(shown::<OptionsRoot>(&mut app));
    assert_eq!(values(&mut app), [40.0, 50.0]);
    // The keys button, of no action, draws disabled.
    let keys = window::<OptionsRoot>(&mut app, 7);
    assert!(app.world().get::<InteractionDisabled>(keys).is_some());
    // Back leaves the settings as they were, whatever the sliders set.
    slide(&mut app, 2, 145.0);
    click::<OptionsRoot>(&mut app, 5);
    assert_eq!(
        *app.world().resource::<ShellScreen>(),
        ShellScreen::MainMenu
    );
    assert!(!shown::<OptionsRoot>(&mut app));
    assert_eq!(written(&dir).share(PlayerSetting::Scroll), 1.0);
    // Opened again, the sliders show the settings, not what they were left at.
    click::<MainMenuRoot>(&mut app, 3);
    assert_eq!(values(&mut app), [40.0, 50.0]);
    // Defaults sets the sliders to the mode's own and writes nothing.
    click::<OptionsRoot>(&mut app, 6);
    assert_eq!(values(&mut app), [80.0, 50.0]);
    assert_eq!(written(&dir).share(PlayerSetting::Sounds), 0.5);
    // Accept takes and writes what the sliders set, 100 of 80 and 145 of 50, and closes.
    slide(&mut app, 1, 100.0);
    slide(&mut app, 2, 145.0);
    click::<OptionsRoot>(&mut app, 4);
    assert_eq!(
        *app.world().resource::<ShellScreen>(),
        ShellScreen::MainMenu
    );
    let mut taken = SettingsFile::default();
    taken.set(PlayerSetting::Sounds, 1.25).unwrap();
    taken.set(PlayerSetting::Scroll, 2.9).unwrap();
    assert_eq!(app.world().resource::<ShellSettings>().file, taken);
    assert_eq!(written(&dir), taken);
}
