use std::process::ExitCode;
use std::sync::Arc;

use bevy::DefaultPlugins;
use bevy::app::{App, AppExit, Plugin, PluginGroup, Startup, Update};
use bevy::asset::{AssetApp, AssetServer};
use bevy::camera::Camera2d;
use bevy::camera::visibility::Visibility;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::message::MessageWriter;
use bevy::ecs::observer::On;
use bevy::ecs::query::{Added, With};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::log::LogPlugin;
use bevy::picking::events::PointerClick;
use bevy::picking::pointer::PointerButton;
use bevy::window::{Window, WindowPlugin};
use campfire_client_files::{ClientFile, LayoutFile, ShellFile};
use campfire_host::exit_code;
use campfire_package::{ModeRead, PackageHeader, Texts};
use campfire_package_disk::PackageDir;
use campfire_package_format::PackageReader;
use campfire_values::PackagePath;

use crate::command_line::ShellArgs;
use crate::error::{ClientLaunchError, ShellLoadError};
use crate::shell::shell_binding::{BoundAction, ShellBinding};
use crate::view::package_source::PackageAssets;
use crate::view::package_source::package_loads::PackageLoads;
use crate::window_layouts::WindowLayoutsPlugin;
use crate::window_layouts::drawn_layout::DrawnLayout;
use crate::window_layouts::layout_sources::LayoutSources;

pub(crate) mod shell_binding;

/// The shell of a mode, which the client opens with no session: its main menu, a drop-down shown
/// at a time, each button's action of the mode's shell file (shell.md, The shell is a client of no
/// session; shell.md, The shell file binds the menus).
#[derive(Debug)]
pub(crate) struct ShellPlugin;

/// The mode the shell opens, read on no map, and its packages' text in its own language.
#[derive(Resource, Debug)]
pub(crate) struct ShellMode {
    mode: ModeRead,
    texts: Texts,
}

/// The shell's binding of its menus, which its plugin draws.
#[derive(Resource, Debug)]
struct ShellMenus(ShellBinding);

/// The main menu's root, whose buttons take their actions as it spawns.
#[derive(Component, Debug)]
struct MainMenuRoot;

/// A button of the main menu that shows the drop-down at `at` among `menus`, the others hidden.
#[derive(Component, Debug)]
struct ShowsMenu {
    at: usize,
    menus: Arc<[Entity]>,
}

impl ShellMode {
    /// The sources a layout of the mode reads, its images loaded by `assets`.
    pub(crate) fn layout_sources<'a>(&'a self, assets: &'a AssetServer) -> LayoutSources<'a> {
        LayoutSources {
            assets,
            texts: &self.texts,
            mode: self.header(),
        }
    }

    fn header(&self) -> &PackageHeader {
        &self.mode.mode().package.header
    }
}

impl Plugin for ShellPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, Self::open);
        app.add_systems(Update, Self::bind_buttons);
    }
}

impl ShellPlugin {
    /// Opens the shell of the mode `args` names and runs it until it leaves: the exit code of its
    /// end, or the refusal that ended its start.
    pub(crate) fn run(args: &ShellArgs) -> Result<ExitCode, ClientLaunchError> {
        let mode = ModeRead::at(&PackageDir::new(&args.mode))?;
        let binding = Self::bind(&mode.mode().package.files)?;
        let texts = Texts::new(&mode, &[])?;
        let mut app = App::new();
        let loads = Arc::new(PackageLoads::default());
        let source = PackageAssets::of(&mode, loads).into_builder();
        app.register_asset_source(PackageAssets::NAME, source);
        let window = WindowPlugin {
            primary_window: Some(Window {
                title: "Campfire".to_owned(),
                ..Window::default()
            }),
            ..WindowPlugin::default()
        };
        app.add_plugins(DefaultPlugins.set(window).disable::<LogPlugin>());
        app.add_plugins((WindowLayoutsPlugin, Self));
        app.insert_resource(ShellMode { mode, texts });
        app.insert_resource(ShellMenus(binding));
        Ok(exit_code(app.run()))
    }

    /// The shell of the mode's package `files`, bound to its layout.
    fn bind(files: &PackageReader) -> Result<ShellBinding, ShellLoadError> {
        let file: ShellFile = Self::file(files, &ShellFile::path())?;
        let layout = Self::file(files, &LayoutFile::path(file.main_menu.layout()))?;
        Ok(ShellBinding::bind(&file, &layout)?)
    }

    /// The client file of `files` at `path`.
    fn file<T: ClientFile>(files: &PackageReader, path: &PackagePath) -> Result<T, ShellLoadError> {
        let bytes = files
            .read_file(path)
            .map_err(|error| ShellLoadError::Read {
                path: path.clone(),
                error: Box::new(error),
            })?;
        T::decode(&bytes).map_err(|error| ShellLoadError::Decode {
            path: path.clone(),
            error: Box::new(error),
        })
    }

    /// Spawns the camera the menus draw with and the main menu.
    fn open(
        menus: Res<'_, ShellMenus>,
        mode: Res<'_, ShellMode>,
        assets: Res<'_, AssetServer>,
        mut commands: Commands<'_, '_>,
    ) {
        commands.spawn(Camera2d);
        let sources = mode.layout_sources(&assets);
        let root = DrawnLayout::spawn(&mut commands, &menus.0.layout, sources);
        commands.entity(root).insert(MainMenuRoot);
    }

    /// Gives each of the main menu's buttons its action as the menu spawns.
    fn bind_buttons(
        layouts: Query<'_, '_, &DrawnLayout, (Added<DrawnLayout>, With<MainMenuRoot>)>,
        menus: Res<'_, ShellMenus>,
        mut commands: Commands<'_, '_>,
    ) {
        let binding = &menus.0;
        for layout in &layouts {
            let shown: Arc<[Entity]> = (binding.menus.iter())
                .map(|&place| layout.window(place))
                .collect();
            for button in &binding.buttons {
                let mut entity = commands.entity(layout.window(button.window));
                match button.action {
                    BoundAction::Show(at) => {
                        entity.insert(ShowsMenu {
                            at,
                            menus: Arc::clone(&shown),
                        });
                        entity.observe(Self::show);
                    }
                    BoundAction::Leave => {
                        entity.observe(Self::leave);
                    }
                }
            }
        }
    }

    /// Shows the drop-down a clicked button shows, the menu's others hidden.
    fn show(
        click: On<'_, '_, PointerClick>,
        buttons: Query<'_, '_, &ShowsMenu>,
        mut shown: Query<'_, '_, &mut Visibility>,
    ) {
        if click.button != PointerButton::Primary {
            return;
        }
        let button = buttons
            .get(click.entity)
            .expect("a show button shows a menu");
        for (at, &menu) in button.menus.iter().enumerate() {
            let mut visibility = shown.get_mut(menu).expect("a menu is a drawn window");
            visibility.set_if_neq(if at == button.at {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        }
    }

    /// Leaves the shell as its leave button is clicked.
    fn leave(click: On<'_, '_, PointerClick>, mut exit: MessageWriter<'_, AppExit>) {
        if click.button == PointerButton::Primary {
            exit.write(AppExit::Success);
        }
    }
}

#[cfg(test)]
mod tests;
