//! The game client, which its binary runs: its command line, its connection, and what its window
//! draws and takes from the player.

use std::env;
use std::path;
use std::process::ExitCode;
use std::sync::Arc;

use bevy::app::App;
use campfire_bots::{BotNames, BotScript};
use campfire_common::{ErrorReport, ExitStatus};
use campfire_console::GameRole;
use campfire_host::{
    ConsoleStdio, KeyFile, KeyFileError, OpenConsole, OrderFile, Os, ProcessVitalsLost,
    VitalsPeriod, VitalsSampler, exit_code,
};
use campfire_log::LogTap;
use campfire_logging::Logging;
use campfire_net_connection::Connect;
use campfire_package::ModePackages;
use campfire_package_disk::PackageDir;
use campfire_process_vitals::ProcessVitals;
use campfire_protocol::Signer;
use campfire_session::{ClientConsole, SimClientSetup};
use campfire_store::{SecretFile, StreamWriter};
use campfire_threads::JoinOutcome;
use campfire_vitals::CountingAllocator;
use tracing::error;

use crate::player_settings::settings_file::SettingsFile;

pub use crate::client_vitals::ClientVitals;
pub use crate::window_vitals::WindowSection;
pub use crate::window_vitals::asset_counts::AssetCounts;
pub use crate::window_vitals::gpu_section::GpuSection;
pub use crate::window_vitals::load_vitals::LoadSection;
pub use crate::window_vitals::pass_clocks::PassSection;

use crate::client_module::ClientEnd;
use crate::command_line::{Args, ClientJob, CommandLine, ConsoleArg, OutcomeArg};
use crate::connection::Connection;
use crate::error::ClientLaunchError;
use crate::link_watch::LinkWatchPlugin;
use crate::outcome_out::OutcomeOutPlugin;
use crate::server_watch::ServerWatch;
use crate::shell::ShellPlugin;

mod action_names;
mod build_preview;
mod chat;
mod client_module;
mod client_packages;
mod client_vitals;
mod command_line;
mod command_panel;
mod connection;
mod control_bar;
mod control_groups;
mod diplomacy;
mod dock_click;
mod end_screens;
mod engine_text;
mod error;
mod gather_click;
mod hosted_server;
mod hud;
mod input_map;
mod input_mode;
mod inventory_bar;
mod item_names;
mod layout_bind_error;
mod learn_keys;
mod link_watch;
mod local_keys;
mod name_texts;
mod orders;
mod outcome_out;
mod own_player;
mod own_result;
mod perk_panel;
mod placing;
mod player_settings;
mod pointer;
mod power_bar;
mod public_timers;
mod rally_click;
mod repair_click;
mod report;
mod right_click;
mod selecting;
mod selection;
mod selection_keys;
mod server_watch;
mod shell;
mod shop_panel;
#[cfg(test)]
mod test_app;
#[cfg(test)]
mod test_shaders;
mod ui_style;
mod use_click;
mod view;
mod vitals_overlay;
mod window_frame;
mod window_layouts;
mod window_leave;
mod window_vitals;

/// What the terminal shows when `RUST_LOG` does not say: the renderer's validation layers report
/// through `wgpu_hal`, loudly, in debug builds, and a vitals' sample is a JSON line the log file
/// keeps.
const TERMINAL_FILTER: &str = "info,wgpu=error,wgpu_hal=off,naga=warn,campfire_vitals=warn";
/// What the log file holds when `CAMPFIRE_LOG_FILTER` does not say: Campfire's messages down to
/// `debug`, and the network stack's rollbacks; of the rest, `info` and above, without the
/// renderer's validation layers.
const FILE_FILTER: &str = "info,campfire_client=debug,campfire_host=debug,campfire_session=debug,campfire_script=debug,\
                           campfire_net_prediction=debug,wgpu=warn,wgpu_hal=off,naga=warn";

/// Runs the client as its command line asks, its process's vitals counted by `allocator`, its
/// global allocator, and gives the exit code it ends with.
pub fn run(allocator: &'static CountingAllocator) -> ExitCode {
    let log = Logging {
        terminal: TERMINAL_FILTER,
        file: FILE_FILTER,
    }
    .start();
    let process =
        ProcessVitalsLost::report(ProcessVitals::open(allocator, Arc::clone(&log.counts)));
    let mut console_out = None;
    match launch(&log.tap, process, &mut console_out) {
        Ok(code) => code,
        Err(error) => {
            if !matches!(error, ClientLaunchError::CommandLine(_)) {
                error!(error = %ErrorReport::of(&error), "the client does not start");
            }
            ExitCode::from(error.status())
        }
    }
}

/// Starts the client and runs it, its console's events taken from `tap`, the stream of its
/// standard output kept in `console_out`, its vitals sampling `process`'s: the exit code of its
/// end, or the refusal that ended its start.
fn launch(
    tap: &LogTap,
    process: Option<ProcessVitals>,
    console_out: &mut Option<StreamWriter>,
) -> Result<ExitCode, ClientLaunchError> {
    let line = Logging::command_line::<CommandLine>(env::args_os())
        .map_err(ClientLaunchError::CommandLine)?;
    let args = match ClientJob::try_from(line)? {
        ClientJob::Shell(shell) => return ShellPlugin::run(&shell),
        ClientJob::Session(args) => *args,
    };
    // Opened before the load and before the server, so its tool hears the client at once, and
    // why it does not start.
    let stdio = args.console.map(|ConsoleArg::Stdio| {
        let OpenConsole { stdio, out } = ConsoleStdio::open(GameRole::Client, tap);
        *console_out = Some(out);
        stdio
    });
    let outcome = args.outcome;
    let packages = Arc::new(ModePackages::at(
        &PackageDir::new(&args.mode),
        args.map.as_ref(),
    )?);
    let script = args.bot.as_ref().map(OrderFile::read).transpose()?;
    let script = script
        .map(|script| BotScript::new(&script, &BotNames::new(packages.load_books())))
        .transpose()?;
    let main = Arc::new(main_key(&args)?);
    let role = args.role.resolve(&packages)?;
    let seen = stdio.as_ref().map(ConsoleStdio::seen);
    let camera = args.server.camera().copied();
    let mut connection = Connection::open(args.server, role, &packages, seen)?;
    let settings = (connection.data()).map_or_else(SettingsFile::default, |data| {
        player_settings::read(data.layout())
    });
    let name = settings.name().cloned();
    let end = match script {
        Some(_) => ClientEnd::Bot,
        None => ClientEnd::Window {
            keeps: connection.keeps(),
            settings,
            mode_dir: path::absolute(&args.mode)
                .expect("the mode loaded from its directory, so its path resolves"),
            camera,
            passes: args.passes,
        },
    };
    let sim_client = SimClientSetup {
        main,
        name,
        session: Signer::generate(Os::SYSTEM.entropy),
        server: connection.pin(),
        role,
        hosting: connection.hosting(),
        packages: Arc::clone(&packages),
        os: Os::SYSTEM,
        data: connection.data(),
        bot: script,
    };
    sim_client.check()?;

    let mut app = App::new();
    end.add(&mut app, &packages);
    sim_client.install(&mut app);
    app.add_plugins(LinkWatchPlugin);
    ClientVitals::install(&mut app, VitalsPeriod::of_env());
    if let Some(process) = process {
        app.world_mut()
            .resource_mut::<VitalsSampler<ClientVitals>>()
            .hold(Box::new(process));
    }
    if let Some(stdio) = stdio {
        app.insert_resource(stdio);
        app.init_resource::<ClientConsole>();
    }
    if outcome == Some(OutcomeArg::Stdout) {
        app.add_plugins(OutcomeOutPlugin);
    }
    let client = SimClientSetup::spawn(app.world_mut());
    connection.link(&mut app, client)?;
    app.world_mut().trigger(Connect { entity: client });
    if let Some(watch) = connection.watch() {
        ServerWatch::install(&mut app, watch);
    }
    let exit = app.run();
    // Stopped, a local server ends the session and publishes its log.
    if connection.stop() == Some(JoinOutcome::Left) {
        error!("the client's own server did not stop in time, and may not have published its log");
        if exit.is_success() {
            return Ok(ExitCode::from(ExitStatus::Failure));
        }
    }
    Ok(exit_code(exit))
}

/// The signer of the player's main key: the key file's, made when missing, or a new one with no
/// file.
fn main_key(args: &Args) -> Result<Signer, KeyFileError> {
    let entropy = Os::SYSTEM.entropy;
    let Some(path) = &args.key else {
        return Ok(Signer::generate(entropy));
    };
    KeyFile::read_or_create(&SecretFile::at(path.clone()), entropy)
}

#[cfg(feature = "internals")]
pub mod bench {
    use criterion::Criterion;

    use crate::pointer::unit_picking;
    use crate::view::effects::{particle_quads, particle_run};
    use crate::view::{look_states, minimap, unit_models};

    /// Runs each bench of the crate whose id criterion's filter takes.
    pub fn run(c: &mut Criterion) {
        unit_picking::bench::picking(c);
        minimap::bench::draw(c);
        unit_models::bench::redress(c);
        look_states::bench::pick_play(c);
        particle_run::bench::step(c);
        particle_quads::bench::build(c);
    }
}
