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
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::schedule::common_conditions::{
    not, on_message, resource_added, resource_changed, resource_exists,
};
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::log::LogPlugin;
use bevy::picking::events::PointerClick;
use bevy::picking::pointer::PointerButton;
use bevy::window::{ExitCondition, WindowCloseRequested, WindowPlugin};
use campfire_client_files::{LayoutFile, ShellFile};
use campfire_host::{ClientLayout, KeyFile, Os, UnixClock, exit_code};
use campfire_package::{ModeRead, PackageHeader, ShownText, Texts};
use campfire_package_disk::PackageDir;
use campfire_store::SecretFile;

use crate::command_line::ShellArgs;
use crate::error::{ClientLaunchError, ShellLoadError};
use crate::player_settings;
use crate::shell::lobby_binding::{LobbyBinding, ShownBot};
use crate::shell::lobby_screen::{LobbyScreenPlugin, LobbyState, ShellLobbySetup};
use crate::shell::match_process::{MatchProcess, MatchProgram};
use crate::shell::options_binding::OptionsBinding;
use crate::shell::options_screen::OptionsScreenPlugin;
use crate::shell::setup_binding::SetupBinding;
use crate::shell::setup_screen::SetupScreenPlugin;
use crate::shell::setup_state::{SetupPlay, SetupState};
use crate::shell::shell_binding::{BoundAction, ShellBinding};
use crate::shell::shell_campaigns::ShellCampaigns;
use crate::shell::shell_maps::ShellMaps;
use crate::shell::shell_screen::ShellScreen;
use crate::shell::shell_settings::ShellSettings;
use crate::view::package_source::PackageAssets;
use crate::view::package_source::package_loads::PackageLoads;
use crate::window_layouts::WindowLayoutsPlugin;
use crate::window_layouts::drawn_layout::DrawnLayout;
use crate::window_layouts::layout_sources::LayoutSources;

mod campaign_run;
mod layout_places;
pub(crate) mod lobby_binding;
pub(crate) mod lobby_lines;
pub(crate) mod lobby_listings;
pub(crate) mod lobby_people;
pub(crate) mod lobby_screen;
pub(crate) mod match_process;
pub(crate) mod options_binding;
pub(crate) mod options_screen;
pub(crate) mod pick_holders;
pub(crate) mod setup_binding;
pub(crate) mod setup_screen;
pub(crate) mod setup_state;
pub(crate) mod shell_binding;
mod shell_campaigns;
mod shell_file;
pub(crate) mod shell_maps;
pub(crate) mod shell_screen;
pub(crate) mod shell_settings;

/// The shell of a mode, which the client opens with no session: its main menu, a drop-down shown
/// at a time, each button's action of the mode's shell file, the setup of a match, the options
/// menu and the lobby its menu opens, and the match one of them plays, while which it has no
/// window (02-engine-core.md, The shell is a client of no session; 02-engine-core.md, The shell
/// file binds the menus; 02-engine-core.md, A match is the shell's child process).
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

/// A button of the main menu that picks the campaign at its place among the shell's.
#[derive(Component, Debug)]
struct PicksCampaign(usize);

/// A button of the main menu that plays the picked campaign at the option's value at its place
/// among the binding's `plays`.
#[derive(Component, Debug)]
struct PlaysCampaign(usize);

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
        app.init_resource::<ShellScreen>();
        app.add_systems(Startup, Self::open);
        app.add_systems(
            Update,
            (
                Self::bind_buttons,
                Self::show_menu.run_if(resource_changed::<ShellScreen>),
                Self::close.run_if(on_message::<WindowCloseRequested>),
                MatchProcess::hide_window.run_if(resource_added::<MatchProcess>),
                // Every system sees a match start, one that ends at once too, and the window goes
                // before it comes back.
                MatchProcess::await_end
                    .run_if(resource_exists::<MatchProcess>)
                    .run_if(not(resource_added::<MatchProcess>)),
            ),
        );
    }
}

impl ShellPlugin {
    /// Opens the shell of the mode `args` names and runs it until it leaves: the exit code of its
    /// end, or the refusal that ended its start.
    pub(crate) fn run(args: &ShellArgs) -> Result<ExitCode, ClientLaunchError> {
        let mode = ModeRead::at(&PackageDir::new(&args.mode))?;
        let texts = Texts::new(&mode, &[])?;
        let files = &mode.mode().package.files;
        let file: ShellFile = shell_file::read(files, &ShellFile::path())?;
        let menu = file.main_menu();
        let layout = shell_file::read(files, &LayoutFile::path(menu.layout()))?;
        let menus =
            ShellBinding::bind(menu, file.campaigns(), &layout).map_err(ShellLoadError::Bind)?;
        let mut app = App::new();
        let settings = player_settings::read(&ClientLayout::at(args.data.clone()));
        if let Some(setup) = file.setup() {
            let fields = setup.fields();
            let layout = shell_file::read(files, &LayoutFile::path(&fields.layout))?;
            let list = shell_file::read(files, &LayoutFile::path(&fields.map_list.layout))?;
            let binding = SetupBinding::bind(setup, &layout, &list, &mode)?;
            app.insert_resource(SetupState::new(&binding.fields, &binding.defaults));
            app.insert_resource(binding);
        }
        if let Some(lobby) = file.lobby() {
            let layout = shell_file::read(files, &LayoutFile::path(&lobby.fields().layout))?;
            let rows = file
                .setup()
                .map_or(&[][..], |setup| &setup.fields().players);
            let header = &mode.mode().package.header;
            let bots = (rows.iter())
                .filter_map(|row| {
                    let name = row.seat.bot()?.clone();
                    let shown = texts.text(ShownText::own(header, &row.text));
                    let shown = shown.unwrap_or_else(|| name.to_string());
                    Some(ShownBot { name, shown })
                })
                .collect();
            let binding = LobbyBinding::bind(lobby, &layout, bots).map_err(ShellLoadError::Bind)?;
            let key = SecretFile::at(ClientLayout::at(args.data.clone()).key_file());
            let main = Arc::new(KeyFile::read_or_create(&key, Os::SYSTEM.entropy)?);
            app.insert_resource(LobbyState::new(ShellLobbySetup {
                relays: settings.relays().to_vec(),
                mode: mode.mode().package.fingerprint(),
                clock: UnixClock::System,
                main,
            }));
            app.insert_resource(binding);
        }
        let sets_up = file.setup().is_some() || file.lobby().is_some();
        if sets_up || !file.campaigns().is_empty() {
            let maps = mode
                .maps()
                .map_err(|error| ShellLoadError::Maps(Box::new(error)))?;
            if !file.campaigns().is_empty() {
                let (campaigns, plays) = (file.campaigns(), &menus.plays);
                app.insert_resource(ShellCampaigns::of(campaigns, plays, &maps, mode.data())?);
            }
            if sets_up {
                app.insert_resource(ShellMaps::of(&mode, &texts, maps)?);
            }
            app.insert_resource(MatchProgram::own().map_err(ShellLoadError::Program)?);
            app.insert_resource(args.clone());
        }
        if let Some(options) = file.options() {
            let name = &options.fields().layout;
            let layout = shell_file::read(files, &LayoutFile::path(name))?;
            app.insert_resource(OptionsBinding::bind(options, &layout)?);
        }
        app.insert_resource(ShellSettings {
            file: settings,
            data: args.data.clone(),
        });
        let loads = Arc::new(PackageLoads::default());
        let source = PackageAssets::of(&mode, loads).into_builder();
        app.register_asset_source(PackageAssets::NAME, source);
        // The shell has no window while its match plays, so it leaves as its window's close is
        // asked for, not as it goes.
        let window = WindowPlugin {
            primary_window: Some(MatchProcess::window()),
            exit_condition: ExitCondition::DontExit,
            ..WindowPlugin::default()
        };
        app.add_plugins(DefaultPlugins.set(window).disable::<LogPlugin>());
        app.add_plugins((WindowLayoutsPlugin, Self));
        if app.world().contains_resource::<SetupBinding>() {
            app.add_plugins(SetupScreenPlugin);
        }
        if app.world().contains_resource::<OptionsBinding>() {
            app.add_plugins(OptionsScreenPlugin);
        }
        if app.world().contains_resource::<LobbyBinding>() {
            app.add_plugins(LobbyScreenPlugin);
        }
        app.insert_resource(ShellMode { mode, texts });
        app.insert_resource(ShellMenus(menus));
        Ok(exit_code(app.run()))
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
                    BoundAction::Setup => {
                        entity.observe(Self::set_up);
                    }
                    BoundAction::Options => {
                        entity.observe(Self::open_options);
                    }
                    BoundAction::Lobby => {
                        entity.observe(Self::open_lobby);
                    }
                    BoundAction::Campaign { campaign, show } => {
                        entity.insert((
                            ShowsMenu {
                                at: show,
                                menus: Arc::clone(&shown),
                            },
                            PicksCampaign(campaign),
                        ));
                        entity.observe(Self::show).observe(Self::pick_campaign);
                    }
                    BoundAction::PlayCampaign(at) => {
                        entity.insert(PlaysCampaign(at));
                        entity.observe(Self::play_campaign);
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

    /// Opens the setup of a skirmish in the menu's place as its button is clicked.
    fn set_up(
        click: On<'_, '_, PointerClick>,
        binding: Res<'_, SetupBinding>,
        mut state: ResMut<'_, SetupState>,
        mut screen: ResMut<'_, ShellScreen>,
    ) {
        if click.button == PointerButton::Primary {
            state.open_to(&binding.fields, SetupPlay::Skirmish);
            *screen = ShellScreen::Setup { listed: None };
        }
    }

    /// Opens the options menu in the menu's place as its button is clicked.
    fn open_options(click: On<'_, '_, PointerClick>, mut screen: ResMut<'_, ShellScreen>) {
        if click.button == PointerButton::Primary {
            *screen = ShellScreen::Options;
        }
    }

    /// Opens the lobby in the menu's place as its button is clicked.
    fn open_lobby(click: On<'_, '_, PointerClick>, mut screen: ResMut<'_, ShellScreen>) {
        if click.button == PointerButton::Primary {
            *screen = ShellScreen::Lobby;
        }
    }

    /// Picks the campaign a clicked button picks, whose drop-down it shows.
    fn pick_campaign(
        click: On<'_, '_, PointerClick>,
        buttons: Query<'_, '_, &PicksCampaign>,
        mut campaigns: ResMut<'_, ShellCampaigns>,
    ) {
        if click.button == PointerButton::Primary {
            let button = buttons
                .get(click.entity)
                .expect("a campaign's button picks one");
            campaigns.pick(button.0);
        }
    }

    /// Plays the picked campaign from its first mission at the clicked button's value of its
    /// option; nothing before a pick.
    fn play_campaign(
        click: On<'_, '_, PointerClick>,
        buttons: Query<'_, '_, &PlaysCampaign>,
        (menus, campaigns): (Res<'_, ShellMenus>, Res<'_, ShellCampaigns>),
        (program, args): (Res<'_, MatchProgram>, Res<'_, ShellArgs>),
        mut commands: Commands<'_, '_>,
    ) {
        if click.button != PointerButton::Primary {
            return;
        }
        let button = buttons
            .get(click.entity)
            .expect("a play's button plays a campaign");
        let Some(run) = campaigns.run(menus.0.plays[button.0].clone()) else {
            return;
        };
        if let Some(played) = program.play_campaign(run, &args) {
            commands.insert_resource(played);
        }
    }

    /// Shows the main menu, or hides it while the shell shows another screen.
    fn show_menu(
        screen: Res<'_, ShellScreen>,
        mut menus: Query<'_, '_, &mut Visibility, With<MainMenuRoot>>,
    ) {
        for mut shown in &mut menus {
            shown.set_if_neq(if *screen == ShellScreen::MainMenu {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        }
    }

    /// Leaves the shell as its window's close is asked for.
    fn close(mut exit: MessageWriter<'_, AppExit>) {
        exit.write(AppExit::Success);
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
