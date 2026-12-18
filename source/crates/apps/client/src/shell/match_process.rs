use std::env;
use std::ffi::OsString;
use std::io::{self, Read as _};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use bevy::ecs::entity::Entity;
use bevy::ecs::query::With;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::window::{PrimaryWindow, Window};
use bevy::winit::{UpdateMode, WinitSettings};
use campfire_common::ErrorReport;
use tracing::{error, info};

use crate::command_line::ShellArgs;
use crate::own_result::OwnResult;
use crate::shell::campaign_run::CampaignRun;

/// The client's own program, which plays the shell's matches.
#[derive(Resource, Debug)]
pub(crate) struct MatchProgram(pub(crate) PathBuf);

/// The match the shell plays, a process of its own, while which the shell has no window, and the
/// campaign it is a mission of, whose victory plays the next (02-engine-core.md, A match is the
/// shell's child process; campaign.md, A mission's end reaches the shell).
#[derive(Resource, Debug)]
pub(crate) struct MatchProcess {
    child: Child,
    campaign: Option<CampaignRun>,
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
        let child = self.spawn(line)?;
        Some(MatchProcess {
            child,
            campaign: None,
        })
    }

    /// Starts the mission `run` plays, of the shell's `args`; none, logged, when it does not
    /// start.
    pub(crate) fn play_campaign(&self, run: CampaignRun, args: &ShellArgs) -> Option<MatchProcess> {
        let child = self.spawn(run.line(args))?;
        Some(MatchProcess {
            child,
            campaign: Some(run),
        })
    }

    /// The process of the command line `line`, its standard output piped to the shell, which
    /// reads the match's outcome there once it ended; none, logged, when it does not start.
    fn spawn(&self, line: Vec<OsString>) -> Option<Child> {
        let mut command = Command::new(&self.0);
        command.args(line).stdout(Stdio::piped());
        if let Some(mut log) = env::var_os(LOG) {
            log.push(".match");
            command.env(LOG, log);
        }
        match command.spawn() {
            Ok(child) => {
                info!(process = child.id(), "the shell's match started");
                Some(child)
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

    /// Once its match ended, plays its campaign's next mission on its victory, or gives the
    /// shell its window back, its failure logged.
    pub(crate) fn await_end(
        mut played: ResMut<'_, Self>,
        (program, args): (Res<'_, MatchProgram>, Res<'_, ShellArgs>),
        mut settings: ResMut<'_, WinitSettings>,
        mut commands: Commands<'_, '_>,
    ) {
        let outcome = match played.child.try_wait() {
            Ok(None) => return,
            Ok(Some(status)) if status.success() => {
                info!("the shell's match ended");
                played.outcome()
            }
            Ok(Some(status)) => {
                error!(%status, "the shell's match failed");
                None
            }
            Err(failure) => {
                error!(error = %ErrorReport::of(&failure), "the shell does not see its match end");
                None
            }
        };
        let next = (played.campaign.take()).and_then(|run| run.after(outcome));
        if let Some(next) = next.and_then(|run| program.play_campaign(run, &args)) {
            *played = next;
            return;
        }
        commands.remove_resource::<Self>();
        commands.spawn((Self::window(), PrimaryWindow));
        *settings = WinitSettings::default();
    }

    /// The outcome its ended match wrote, of the first `OUTPUT_LEN_MAX` bytes of its output; none
    /// of one it wrote none of, or whose output does not read.
    fn outcome(&mut self) -> Option<OwnResult> {
        let mut output = Vec::new();
        let read = self.child.stdout.take()?;
        read.take(OwnResult::OUTPUT_LEN_MAX)
            .read_to_end(&mut output)
            .ok()?;
        OwnResult::of_output(&output)
    }

    /// Waits until its process ended, which the shell has not seen yet.
    #[cfg(test)]
    pub(crate) fn wait(&mut self) {
        self.child.wait().unwrap();
    }

    /// The shell's window.
    pub(crate) fn window() -> Window {
        Window {
            title: "Campfire".to_owned(),
            ..Window::default()
        }
    }
}
