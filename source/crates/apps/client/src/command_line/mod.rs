use std::net::SocketAddr;
use std::num::NonZeroU32;
use std::path::{self, Path, PathBuf};

use bevy::ecs::resource::Resource;
use campfire_common::{DeclaredName, MapName, PlayerSlot, Tick, TlsKey};
use campfire_host::{JoinRole, OrderFile, PlayerSlotBotArg, ReadReport, ReportCamera, ReportDir};
use campfire_mode::{OptionValue, PlayerSlotPick, TeamPick};
use campfire_package::ModePackages;
use campfire_protocol::{PublicKey, SessionLog};
use campfire_values::TeamSet;
use clap::{Parser, ValueEnum};

use crate::command_line::error::{ArgsError, ServerAddressError, TeamNameError, UnknownTeam};
use crate::window_vitals::pass_clocks::PassTimes;

pub(crate) mod error;

/// What the command line names: the orders file a bot plays, the player's key file, whether the
/// player plays or watches and the teams it watches, the mode to play and its map, and the server:
/// as its listing gives it, a local one, one the player hosts, or a local one that replays a
/// report, each with the data directory; a report names the mode, the map and the role itself; and
/// whether a window times its render passes.
#[derive(Debug)]
pub(crate) struct Args {
    pub(crate) bot: Option<OrderFile>,
    pub(crate) role: RoleArg,
    pub(crate) key: Option<PathBuf>,
    pub(crate) mode: PathBuf,
    pub(crate) map: Option<MapName>,
    pub(crate) server: PlayedServer,
    pub(crate) console: Option<ConsoleArg>,
    pub(crate) outcome: Option<OutcomeArg>,
    pub(crate) passes: PassTimes,
}

/// What the client starts: the shell of a mode, or a session.
#[derive(Debug)]
pub(crate) enum ClientJob {
    Shell(ShellArgs),
    Session(Box<Args>),
}

/// What a command line that opens a mode's shell names: the mode's package directory, and the data
/// directory of the matches it starts.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub(crate) struct ShellArgs {
    pub(crate) mode: PathBuf,
    pub(crate) data: PathBuf,
}

/// Where a game's console reads its requests and writes its replies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum ConsoleArg {
    /// Its standard input and output, a JSON line each, its log staying on standard error.
    Stdio,
}

/// Where a game writes its match's outcome for the program that started it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum OutcomeArg {
    /// Its standard output, a JSON line, as its end reaches it.
    Stdout,
}

/// Whether the player plays or watches, with the names of the teams a spectator watches, which
/// the mode's packages resolve.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum RoleArg {
    Play,
    Watch { teams: Vec<DeclaredName> },
}

/// The server the client plays on.
#[derive(Debug)]
pub(crate) enum PlayedServer {
    /// A server elsewhere, as its listing gives it, and the data directory, if one is named.
    Remote {
        address: SocketAddr,
        tls_key: TlsKey,
        key: PublicKey,
        tick_hz: NonZeroU32,
        data: Option<PathBuf>,
    },
    /// A local server, on a thread of the client's process.
    Local(OwnServerArgs),
    /// A server the player hosts, on a thread of the client's process, which waits for players in
    /// the player slots `waits`, listening on `port` of every interface, the OS's choice when 0, on
    /// the relays of the data directory's settings (08-sessions.md, The host's server runs in the
    /// client).
    Hosted {
        server: OwnServerArgs,
        waits: Vec<PlayerSlot>,
        port: u16,
    },
    /// A local server that replays the report `report` through the tick `through`, its client
    /// watching with its camera where the report's stood, `camera`, its data in the data
    /// directory `data`, whose server's key signed the report's log (08-sessions.md, The client
    /// opens a report).
    Replay {
        log: Box<SessionLog>,
        source: PathBuf,
        through: Tick,
        camera: ReportCamera,
        data: PathBuf,
    },
}

/// What a session on a server of the client's own names: the bots of `bots`, the values `options`
/// picks of the mode's options and `player_slot_picks` of its player slots' choices, the teams
/// `teams` picks of its player slots, and its data in the data directory `data`, which it needs.
#[derive(Debug)]
pub(crate) struct OwnServerArgs {
    pub(crate) bots: Vec<PlayerSlotBotArg>,
    pub(crate) options: Vec<OptionValue>,
    pub(crate) player_slot_picks: Vec<PlayerSlotPick>,
    pub(crate) teams: Vec<TeamPick>,
    pub(crate) data: PathBuf,
}

/// What the line of a server of the client's own names: its mode's directory, and the rest.
#[derive(Debug)]
struct OwnServerRead {
    mode: PathBuf,
    server: OwnServerArgs,
}

/// The client's command line: one of its jobs, each a subcommand (02-engine-core.md, The
/// client's jobs are subcommands).
#[derive(Debug, Parser)]
#[command(version)]
pub(crate) struct CommandLine {
    #[command(subcommand)]
    play: Play,
}

/// What the client does.
#[derive(Debug, clap::Subcommand)]
enum Play {
    /// Opens the mode's shell, its main menu, where the player sets up a match and plays it
    /// (12-client.md, The shell is a client of no session)
    Shell(Shell),
    /// Joins a session on a server, as its listing gives it
    Join(Join),
    /// Plays the mode alone on a local server, a thread of the client's process
    Local(Local),
    /// Hosts a session of the mode on a server on a thread of the client's process, listed on the
    /// relays of the data directory's settings, which players join over the network, the client's
    /// player among them; the session ends as the client does
    Host(Host),
    /// Opens a report the client wrote: a local server replays its log through its tick and holds
    /// there paused, the client watching every unit with its camera where the report's stood; the
    /// mode and the map are the report's (08-sessions.md, The client opens a report)
    Report(Report),
}

/// What a player of a session names, of a server elsewhere or a local one.
#[derive(Debug, clap::Args)]
struct Player {
    /// Plays the orders file's script as a bot, with no window
    #[arg(long, value_name = "ORDERS FILE", conflicts_with = "spectate")]
    bot: Option<PathBuf>,
    /// The player's key file, made when missing; without it, the player is a new key each run
    #[arg(long, value_name = "KEY FILE")]
    key: Option<PathBuf>,
    /// Watches the session as a spectator, with no player slot; of a local server, which then
    /// admits it as its one spectator, who sees every unit
    #[arg(long)]
    spectate: bool,
    /// The mode's map the session plays, as the listing names it; the mode's only map when it has
    /// one
    #[arg(long, value_name = "NAME")]
    map: Option<MapName>,
    /// Answer a tool's requests over a console, as the tool that started the client asks; a local
    /// match starts paused after its first tick, and the end of the console's input stops the
    /// client
    #[arg(long, value_name = "STREAMS")]
    console: Option<ConsoleArg>,
    /// Writes the match's outcome for the program that started the client, as a shell asks of a
    /// campaign's mission
    #[arg(long, value_name = "STREAM", conflicts_with = "console")]
    outcome: Option<OutcomeArg>,
    /// Times each render pass on the GPU, which the vitals' panel shows, at the cost of a query
    /// in each pass (02-engine-core.md, The GPU's pass times on request)
    #[arg(long, conflicts_with = "bot")]
    gpu_times: bool,
}

/// A session on a server elsewhere, as its listing gives it.
#[derive(Debug, clap::Args)]
struct Join {
    #[command(flatten)]
    player: Player,
    /// The data directory, which keeps the newest receipt of the session
    #[arg(long, value_name = "DIRECTORY")]
    data: Option<PathBuf>,
    /// A team whose view the spectator watches, in a session whose spectators watch teams' views;
    /// every team's together without one
    #[arg(
        long,
        value_name = "TEAM",
        requires = "spectate",
        value_parser = CommandLine::team
    )]
    watch: Vec<DeclaredName>,
    /// The mode's package directory
    mode: PathBuf,
    /// The server's address, as its listing gives it
    #[arg(value_parser = CommandLine::server_address)]
    address: SocketAddr,
    /// The server's TLS key, in hex
    tls_key: TlsKey,
    /// The server's public key, in hex
    server_key: PublicKey,
    /// The session's ticks a second
    tick_hz: NonZeroU32,
}

/// A match on a local server, whose spectator sees every unit, so it names no team.
#[derive(Debug, clap::Args)]
struct Local {
    #[command(flatten)]
    player: Player,
    #[command(flatten)]
    server: OwnServer,
}

/// A session the player hosts.
#[derive(Debug, clap::Args)]
struct Host {
    #[command(flatten)]
    player: Player,
    #[command(flatten)]
    server: OwnServer,
    /// A player slot whose player the match waits for before it starts, other than the host's
    /// player's 0; every other player slot no bot holds is open to a late join
    #[arg(long = "wait", value_name = "PLAYER_SLOT")]
    waits: Vec<u32>,
    /// The UDP port the server listens on, on every interface; the OS's choice by default
    #[arg(long, value_name = "PORT", default_value_t = 0)]
    port: u16,
}

/// What a session on a server of the client's own names.
#[derive(Debug, clap::Args)]
struct OwnServer {
    /// The data directory, which keeps the server's data and the newest receipt of the session
    #[arg(long, value_name = "DIRECTORY")]
    data: PathBuf,
    /// A bot of the mode, by its name, on the server, in a player slot other than the
    /// player's 0, or in any player slot of a client that watches
    #[arg(
        long = "server-bot",
        value_name = "PLAYER_SLOT=BOT",
        value_parser = PlayerSlotBotArg::mode
    )]
    server_bots: Vec<PlayerSlotBotArg>,
    /// The order script of a bot of the server, its orders at their ticks, in a player slot
    /// as `--server-bot` takes one
    #[arg(
        long = "server-orders",
        value_name = "PLAYER_SLOT=ORDERS FILE",
        value_parser = PlayerSlotBotArg::orders
    )]
    server_orders: Vec<PlayerSlotBotArg>,
    /// A value of one of the mode's options for the server's session, as name=value; an
    /// option not named takes its default
    #[arg(long = "option", value_name = "NAME=VALUE")]
    options: Vec<OptionValue>,
    /// A value of one of the mode's choices of values for a player slot of the server's
    /// session, the player's 0 among them, as player_slot:choice=value; a player slot's choice not
    /// named starts unpicked
    #[arg(long = "pick", value_name = "PLAYER_SLOT:CHOICE=VALUE")]
    player_slot_picks: Vec<PlayerSlotPick>,
    /// The team of a player slot of the server's session, the player's 0 among them, as
    /// player_slot=team, by one of the mode's teams' names: the players of one team are allies; a
    /// player slot not named fills the teams in the mode's order
    #[arg(long = "team", value_name = "PLAYER_SLOT=TEAM")]
    teams: Vec<TeamPick>,
    /// The mode's package directory
    mode: PathBuf,
}

/// The shell of a mode.
#[derive(Debug, clap::Args)]
struct Shell {
    /// The data directory, which each match it starts keeps its data in
    #[arg(long, value_name = "DIRECTORY")]
    data: PathBuf,
    /// The mode's package directory
    mode: PathBuf,
}

/// A report the client wrote.
#[derive(Debug, clap::Args)]
struct Report {
    /// The data directory, whose server's key signed the report's log; the one that holds the
    /// report when none is given
    #[arg(long, value_name = "DIRECTORY")]
    data: Option<PathBuf>,
    /// The report's folder, as the client wrote it in its data directory's `reports`
    report: PathBuf,
    /// Times each render pass on the GPU, as a session's window does
    #[arg(long)]
    gpu_times: bool,
}

/// What the command line clap read as `line` names; an error for a server bot in player slot 0 of a
/// client that plays it.
impl TryFrom<CommandLine> for ClientJob {
    type Error = ArgsError;

    fn try_from(line: CommandLine) -> Result<Self, ArgsError> {
        match line.play {
            Play::Shell(Shell { mode, data }) => Ok(Self::Shell(ShellArgs { mode, data })),
            Play::Join(join) => {
                let server = PlayedServer::Remote {
                    address: join.address,
                    tls_key: join.tls_key,
                    key: join.server_key,
                    tick_hz: join.tick_hz,
                    data: join.data,
                };
                let args = join.player.args(join.watch, join.mode, server);
                Ok(Self::Session(Box::new(args)))
            }
            Play::Local(Local { player, server }) => {
                let OwnServerRead { mode, server: own } = server.read(&player)?;
                let args = player.args(Vec::new(), mode, PlayedServer::Local(own));
                Ok(Self::Session(Box::new(args)))
            }
            Play::Host(Host {
                player,
                server,
                waits,
                port,
            }) => {
                let OwnServerRead { mode, server: own } = server.read(&player)?;
                let server = PlayedServer::Hosted {
                    server: own,
                    waits: waits.into_iter().map(PlayerSlot::new).collect(),
                    port,
                };
                let args = player.args(Vec::new(), mode, server);
                Ok(Self::Session(Box::new(args)))
            }
            Play::Report(Report {
                data,
                report,
                gpu_times,
            }) => Args::of_report(&report, data, PassTimes::of(gpu_times))
                .map(|args| Self::Session(Box::new(args))),
        }
    }
}

impl OwnServer {
    /// What a line of it names for `player`, and its mode's directory; an error for a server bot
    /// in player slot 0 of a client that plays it.
    fn read(self, player: &Player) -> Result<OwnServerRead, ArgsError> {
        let bots: Vec<_> = (self.server_bots.into_iter())
            .chain(self.server_orders)
            .collect();
        let plays = |bot: &PlayerSlotBotArg| bot.player_slot == PlayerSlot::new(0);
        if !player.spectate && bots.iter().any(plays) {
            return Err(ArgsError::ClientPlayerSlot);
        }
        Ok(OwnServerRead {
            mode: self.mode,
            server: OwnServerArgs {
                bots,
                options: self.options,
                player_slot_picks: self.player_slot_picks,
                teams: self.teams,
                data: self.data,
            },
        })
    }
}

impl Player {
    /// What a line of it names: a player, or a spectator of `teams`, of the mode at `mode` on
    /// `server`.
    fn args(self, teams: Vec<DeclaredName>, mode: PathBuf, server: PlayedServer) -> Args {
        let role = if self.spectate {
            RoleArg::Watch { teams }
        } else {
            RoleArg::Play
        };
        Args {
            bot: self.bot.map(OrderFile::from),
            role,
            key: self.key,
            mode,
            map: self.map,
            server,
            console: self.console,
            outcome: self.outcome,
            passes: PassTimes::of(self.gpu_times),
        }
    }
}

impl Args {
    /// What a line that opens the report `report` names: the report's mode and map, its client
    /// watching as a new key, its data directory `data`, or the one that holds the report, two
    /// folders up, as a client writes its reports into its data directory's `reports`. An error
    /// for a report whose path does not resolve, whose facts do not read, or that no data
    /// directory holds; its window's passes timed as `passes` says.
    fn of_report(
        report: &Path,
        data: Option<PathBuf>,
        passes: PassTimes,
    ) -> Result<Self, ArgsError> {
        let report = path::absolute(report).map_err(ArgsError::ReportPath)?;
        let held = report.parent().and_then(Path::parent).map(Path::to_owned);
        let data = data.or(held).ok_or(ArgsError::ReportData)?;
        let dir = ReportDir::at(report);
        let ReadReport { facts, log } = dir.read().map_err(ArgsError::Report)?;
        Ok(Self {
            bot: None,
            role: RoleArg::Watch { teams: Vec::new() },
            key: None,
            mode: facts.mode_dir,
            map: Some(facts.map),
            server: PlayedServer::Replay {
                log: Box::new(log),
                source: dir.log(),
                through: facts.tick,
                camera: facts.camera,
                data,
            },
            console: None,
            outcome: None,
            passes,
        })
    }
}

impl PlayedServer {
    /// Where the window's camera starts: a replayed report's, else where the package's camera
    /// file starts it.
    pub(crate) const fn camera(&self) -> Option<&ReportCamera> {
        match self {
            Self::Replay { camera, .. } => Some(camera),
            Self::Remote { .. } | Self::Local(_) | Self::Hosted { .. } => None,
        }
    }
}

impl RoleArg {
    /// The role of a join to a session of the mode `packages` holds: a spectator watches the
    /// teams it names, every team's when it names none; an error for a name no team of the mode
    /// has.
    pub(crate) fn resolve(&self, packages: &ModePackages) -> Result<JoinRole, UnknownTeam> {
        let names = match self {
            Self::Play => return Ok(JoinRole::Play),
            Self::Watch { teams } if teams.is_empty() => {
                return Ok(JoinRole::Watch {
                    teams: TeamSet::ALL,
                });
            }
            Self::Watch { teams } => teams,
        };
        let manifest = packages.manifest();
        let watched = names.iter().map(|name| {
            manifest
                .team_named(name.as_str())
                .ok_or_else(|| UnknownTeam(name.clone()))
        });
        Ok(JoinRole::Watch {
            teams: watched.collect::<Result<_, _>>()?,
        })
    }
}

impl CommandLine {
    /// The server's address `text` names; an error for one that names no host or no port.
    fn server_address(text: &str) -> Result<SocketAddr, ServerAddressError> {
        let address: SocketAddr = text.parse().map_err(ServerAddressError::Syntax)?;
        if address.ip().is_unspecified() {
            return Err(ServerAddressError::Unspecified);
        }
        if address.port() == 0 {
            return Err(ServerAddressError::NoPort);
        }
        Ok(address)
    }

    /// The team `text` names, as the mode's teams are named.
    fn team(text: &str) -> Result<DeclaredName, TeamNameError> {
        DeclaredName::new(text).ok_or(TeamNameError)
    }
}

#[cfg(test)]
mod tests;
