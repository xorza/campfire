use std::env;
use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::time::Duration;

use bevy::ecs::entity::Entity;
use bevy::ecs::query::With;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Query, ResMut};
use bevy::window::{PrimaryWindow, Window};
use bevy::winit::{UpdateMode, WinitSettings};
use campfire_common::ErrorReport;
use tracing::{error, info};

/// The client's own program, which plays the shell's matches.
#[derive(Resource, Debug)]
pub(crate) struct MatchProgram(pub(crate) PathBuf);

/// The match the shell plays, a process of its own, while which the shell has no window
/// (02-engine-core.md, A match is the shell's child process).
#[derive(Resource, Debug)]
pub(crate) struct MatchProcess {
    child: Child,
}

/// How often the shell looks whether its match ended: often enough that its window follows the
/// match's at once.
const POLL: Duration = Duration::from_millis(50);

/// The variable that names the JSON log, which a match takes as its own, `.match` after the
/// shell's, as a process starts its log's file anew.
const LOG: &str = "CAMPFIRE_LOG";

impl MatchProgram {
    /// The program this process runs.
    pub(crate) fn own() -> io::Result<Self> {
        env::current_exe().map(Self)
    }

    /// Starts the match of the command line `line`; none, logged, when it does not start.
    pub(crate) fn play(&self, line: Vec<OsString>) -> Option<MatchProcess> {
        let mut command = Command::new(&self.0);
        command.args(line);
        if let Some(mut log) = env::var_os(LOG) {
            log.push(".match");
            command.env(LOG, log);
        }
        match command.spawn() {
            Ok(child) => {
                info!(process = child.id(), "the shell's match started");
                Some(MatchProcess { child })
            }
            Err(failure) => {
                error!(error = %ErrorReport::of(&failure), "the shell's match does not start");
                None
            }
        }
    }
}

impl MatchProcess {
    /// Takes the shell's window away as its match starts; its app wakes to look for the match's
    /// end alone.
    pub(crate) fn hide_window(
        windows: Query<'_, '_, Entity, With<PrimaryWindow>>,
        mut settings: ResMut<'_, WinitSettings>,
        mut commands: Commands<'_, '_>,
    ) {
        for window in &windows {
            commands.entity(window).despawn();
        }
        let wake = UpdateMode::reactive_low_power(POLL);
        *settings = WinitSettings {
            focused_mode: wake,
            unfocused_mode: wake,
        };
    }

    /// Gives the shell its window back once its match ended, its failure logged.
    pub(crate) fn await_end(
        mut played: ResMut<'_, Self>,
        mut settings: ResMut<'_, WinitSettings>,
        mut commands: Commands<'_, '_>,
    ) {
        match played.child.try_wait() {
            Ok(None) => return,
            Ok(Some(status)) if status.success() => info!("the shell's match ended"),
            Ok(Some(status)) => error!(%status, "the shell's match failed"),
            Err(failure) => {
                error!(error = %ErrorReport::of(&failure), "the shell does not see its match end");
            }
        }
        commands.remove_resource::<Self>();
        commands.spawn((Self::window(), PrimaryWindow));
        *settings = WinitSettings::default();
    }

    /// The shell's window.
    pub(crate) fn window() -> Window {
        Window {
            title: "Campfire".to_owned(),
            ..Window::default()
        }
    }
}
