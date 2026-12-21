//! Headless game server: opens a session of a mode on an address, lets its players join over
//! the stack's UDP, runs the match, and writes the session log once the session ends. Its data
//! directory, which it holds locked while it runs, keeps its key. Ctrl-C, `SIGTERM` or `SIGHUP`,
//! each unless its start ignored it, stops it by an exit with code 130: its links close and its
//! port mapping goes, and its session waits in the journal for the next start to restore; a
//! second signal ends it at once. With `--relay`, it lists its session on those Nostr relays,
//! for a client's lobby to find. With `--console stdio`, it answers a tool's requests on its
//! standard streams and sends its log's events there, and the end of its input stops it as the
//! first signal does.
//!
//! Logs go to standard error, filtered by `RUST_LOG` (`info` by default). With `CAMPFIRE_LOG` set
//! to a path, they also go there as JSON lines, filtered by `CAMPFIRE_LOG_FILTER` (Campfire's
//! `debug` by default) with the directives of `CAMPFIRE_LOG_FILTER_EXTRA` added.

use std::env;
use std::net::SocketAddr;
use std::num::NonZeroUsize;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;

use bevy_app::Last;
use campfire_common::{ErrorReport, TlsKey};
use campfire_console::GameRole;
use campfire_host::{
    ConsoleStdio, JournalFailed, KeyFile, Listening, OpenConsole, Os, ProcessVitalsLost, Publisher,
    RestoredSession, ServerBots, ServerDir, ServerSetup, exit_code,
};
use campfire_log::LogEvent;
use campfire_log::LogTap;
use campfire_logging::Logging;
use campfire_net_endpoint::Endpoint;
use campfire_net_port_map::PortMap;
use campfire_net_socket::ServerSocket;
use campfire_package::ModePackages;
use campfire_package_disk::PackageDir;
use campfire_platform::StopSignals;
use campfire_process_vitals::ProcessVitals;
use campfire_protocol::{ListingFields, ListingPhase};
use campfire_relays::RelayWriter;
use campfire_session::{
    LobbyOpenError, ServerAppSetup, ServerRun, SessionLister, SessionOpening, UdpLinks,
};
use campfire_store::StreamWriter;
use campfire_vitals::{CountingAllocator, ProcessReader};
use tracing::{error, info};

use crate::command_line::{Args, CommandLine, ConsoleArg, ListingArgs};
use crate::error::LaunchError;
use crate::opening::error::OpeningError;
use crate::opening::{Opening, OpeningSetup, RestoreWindow};

mod command_line;
mod error;
mod opening;

/// The process's allocator, which its vitals read: a static, as Rust takes the global allocator
/// only as one (02-engine-core.md, A counting allocator ships).
#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator::new();

/// What the terminal shows when `RUST_LOG` does not say: no vitals' sample, a JSON line the
/// log file keeps.
const TERMINAL_FILTER: &str = "info,campfire_vitals=warn";
/// What the log file holds when `CAMPFIRE_LOG_FILTER` does not say: Campfire's messages down to
/// `debug`, and the stack's rollbacks; of the rest, `info` and above.
const FILE_FILTER: &str = "info,campfire_server=debug,campfire_host=debug,campfire_session=debug,campfire_runner=debug,\
                           campfire_script=debug,campfire_net_prediction=debug";

fn main() -> ExitCode {
    let log = Logging {
        terminal: TERMINAL_FILTER,
        file: FILE_FILTER,
    }
    .start();
    let process =
        ProcessVitalsLost::report(ProcessVitals::open(&ALLOCATOR, Arc::clone(&log.counts)))
            .map(|process| -> Box<dyn ProcessReader> { Box::new(process) });
    let mut console_out = None;
    match run(&log.tap, process, &mut console_out) {
        Ok(code) => code,
        Err(error) => {
            refused(&error);
            ExitCode::from(error.status())
        }
    }
}

/// Starts the server and runs it, its console's events taken from `tap`, the stream of its
/// standard output kept in `console_out`, its vitals sampling `process`'s: the exit code of its
/// end, or the refusal that ended its start.
fn run(
    tap: &LogTap,
    process: Option<Box<dyn ProcessReader>>,
    console_out: &mut Option<StreamWriter>,
) -> Result<ExitCode, LaunchError> {
    // Caught first, so a signal during the start stops the server at its first frame.
    let stop = StopSignals::catch()?;
    let line =
        Logging::command_line::<CommandLine>(env::args_os()).map_err(LaunchError::CommandLine)?;
    let args = Args::from(line);
    if let Some(listing) = &args.listing {
        listing.check()?;
    }
    // Opened before the load, so its tool hears the server at once; its requests wait for the
    // first frame, as its input's end does.
    let console = args.console.map(|ConsoleArg::Stdio| {
        let OpenConsole { stdio, out } = ConsoleStdio::open(GameRole::Server, tap);
        *console_out = Some(out);
        Box::new(stdio)
    });
    let scripts = args.bot_scripts()?;
    let Args {
        data,
        times,
        mode,
        map,
        host,
        options,
        player_slot_picks,
        teams,
        address,
        port_map,
        listing,
        ..
    } = args;
    let data = ServerDir::open(&data)?;
    let signer = Arc::new(KeyFile::read_or_create(
        &data.layout().key_file(),
        Os::SYSTEM.entropy,
    )?);
    // The socket binds before any session opens, so a port in use ends the start and leaves the
    // data as it was.
    let socket = ServerSocket::bind(address, UdpLinks::server(&signer))?;
    let tls_key = socket.tls_key().expect("a raw key's identity");
    let no_session = |error| LaunchError::Session {
        data: data.layout().path().to_owned(),
        error,
    };
    // A waiting session names its own map, which its restore, or its end, replays.
    let waiting = Opening::waiting(&data).map_err(no_session)?;
    let journal = waiting.as_ref().map(|session| &session.terms().map);
    let map = Opening::map(journal, map).map_err(no_session)?;
    let packages = ModePackages::at(&PackageDir::new(&mode), map.as_ref())?;
    let bots = ServerBots::new(scripts.player_slots, scripts.takeover.as_ref(), &packages)?;
    let setup = OpeningSetup {
        data: &data,
        packages,
        server: ServerSetup {
            signer,
            times,
            os: Os::SYSTEM,
        },
        bots,
        host,
        options,
        player_slot_picks,
        teams,
    };
    let opening = open(waiting, setup).map_err(no_session)?;
    let local = socket.local_address();
    let admission = UdpLinks::admission(opening.seats(), opening.server().times.grace());
    let lister = listing
        .map(|listing| lister(listing, &opening, local, tls_key))
        .transpose()?;
    let listening = announce(&opening, &mode, local, tls_key);
    let session = opening.session.span();
    let port_map = port_map
        .then(|| PortMap::start(local, "campfire"))
        .flatten();
    let mut app = ServerAppSetup {
        opening: opening.session,
        data,
        endpoint: Endpoint::from(socket.endpoint(admission)),
        run: ServerRun::Dedicated {
            stop,
            listening,
            console,
            process,
        },
    }
    .build();
    if let Some(lister) = lister {
        app.insert_resource(lister);
        app.add_systems(Last, SessionLister::<RelayWriter>::list);
    }
    let exit = session.in_scope(|| app.run());
    // The endpoint closes each link before the mapping goes, whose delete can wait a UPnP request's
    // 10 s, which no client waits for (11-net-stack/port-map.md, A server maps its own port).
    drop(app);
    drop(port_map);
    Ok(exit_code(exit))
}

/// Logs `error`, the refusal that ended the start: a journal that keeps no files as the event a
/// check reads, a command line not at all, as its parser printed it.
fn refused(error: &LaunchError) {
    match error {
        LaunchError::CommandLine(_) => {}
        LaunchError::Session {
            error: error @ OpeningError::Open(LobbyOpenError::KeepFiles(_)),
            ..
        } => JournalFailed {
            error: ErrorReport::of(error).to_string(),
        }
        .log(),
        error => error!(error = %ErrorReport::of(error), "the server does not start"),
    }
}

/// The session `waiting` in the data directory to restore, or a new one of the mode `setup`
/// holds, with its bots, its visibility and its server.
fn open(
    waiting: Option<RestoredSession>,
    setup: OpeningSetup<'_>,
) -> Result<Opening, OpeningError> {
    let publisher = Publisher {
        data: setup.data,
        packages: &setup.packages,
        signer: &setup.server.signer,
    };
    let window = RestoreWindow {
        length: setup.server.times.restore_window(),
        now: setup.server.os.clock.unix_now(),
    };
    let found = Opening::find(waiting, window, publisher)?;
    Opening::of(found, setup)
}

/// The lister of the session `opening` opens on `listing`'s relays, whose players join by
/// `listing`'s address or else `local`, the socket's, when that names one host, and pin
/// `tls_key`; an error when neither names one.
fn lister(
    listing: ListingArgs,
    opening: &Opening,
    local: SocketAddr,
    tls_key: TlsKey,
) -> Result<SessionLister<RelayWriter>, LaunchError> {
    let address = (listing.address)
        .or_else(|| (!local.ip().is_unspecified()).then_some(local))
        .ok_or(LaunchError::ListedAddress { listening: local })?;
    let terms = opening.terms();
    let fields = ListingFields {
        session_id: terms.session_id(),
        address,
        tls_key,
        tick_hz: terms.tick_hz,
        release: terms.release,
        mode: terms.mode,
        map: terms.map.clone(),
        player_slots: u16::try_from(terms.player_slots.len())
            .expect("a session's player slots fit 16 bits"),
        open: 0,
        phase: ListingPhase::Waiting,
        roster: Vec::new(),
    };
    let writer = RelayWriter::start(
        listing.relays,
        NonZeroUsize::MIN,
        opening.server().os.entropy,
    );
    Ok(SessionLister::new(writer, fields, opening.server()))
}

/// What the server logs once its transport listens for the session `opening` starts: how a
/// player joins it, through its socket's address `address` and the TLS key `tls_key`; and logs
/// now, for a new session, that it opened, of the mode `mode`.
fn announce(opening: &Opening, mode: &Path, address: SocketAddr, tls_key: TlsKey) -> Listening {
    let terms = opening.terms();
    if let SessionOpening::New(_) = opening.session {
        info!(
            session = %terms.session_id(),
            %address,
            players = terms.player_slots.len(),
            mode = %mode.display(),
            "opened a session"
        );
    }
    let key = terms.server_key;
    let tick_hz = terms.tick_hz;
    Listening {
        address,
        tls_key,
        server_key: key,
        tick_hz,
        join: format!(
            "campfire-client join {} <this machine's LAN address>:{} {tls_key} {key} {tick_hz}",
            mode.display(),
            address.port()
        ),
    }
}
