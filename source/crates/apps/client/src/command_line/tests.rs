use std::error::Error;
use std::ffi::OsString;

use campfire_common::{NotHex, Version};
use campfire_harness::FixedSession;
use campfire_host::{BotArg, ClientLayout, PlayerSlotBotArgError, ReportFile};
use campfire_runner::SessionWorld;
use campfire_store::DurableFile;
use campfire_store::internals::TestDir;
use campfire_test_packages::TestMode;
use campfire_values::Team;
use clap::error::ErrorKind;

use super::*;

/// What clap reads from `args`; its error when it refuses them.
fn line(args: &[&str]) -> Result<CommandLine, clap::Error> {
    CommandLine::try_parse_from(["campfire-client"].iter().chain(args).map(OsString::from))
}

/// The session `line` starts; its error when the line is refused.
fn session_of(line: CommandLine) -> Result<Args, ArgsError> {
    match ClientJob::try_from(line)? {
        ClientJob::Session(args) => Ok(*args),
        ClientJob::Shell(shell) => panic!("a session's line opens a shell: {shell:?}"),
    }
}

fn read(args: &[&str]) -> Args {
    session_of(line(args).unwrap()).unwrap()
}

#[test]
fn a_shell_line_opens_the_modes_shell() {
    let opened = ClientJob::try_from(line(&["shell", "--data", "data", "modes/game"]).unwrap());
    let Ok(ClientJob::Shell(shell)) = opened else {
        panic!("a shell's line opens its shell: {opened:?}");
    };
    assert_eq!(
        shell,
        ShellArgs {
            mode: PathBuf::from("modes/game"),
            data: PathBuf::from("data"),
        }
    );
    assert_eq!(
        refused(&["shell"]).kind(),
        ErrorKind::MissingRequiredArgument
    );
}

/// The error clap gives for `args`, which it refuses.
fn refused(args: &[&str]) -> clap::Error {
    line(args).unwrap_err()
}

/// The error clap gives for `args`, whose value its parser refuses with the error under it.
fn invalid(args: &[&str]) -> clap::Error {
    let error = refused(args);
    assert_eq!(error.kind(), ErrorKind::ValueValidation, "{args:?}");
    error
}

/// A server's key, and its TLS key, as a listing writes them.
const KEY: &str = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";

fn tls_key() -> String {
    "03".repeat(32)
}

#[test]
fn the_command_line_names_a_remote_or_a_local_server_or_its_flaw() {
    let (key, tls_key) = (KEY, tls_key());
    let join = ["mode", "10.0.0.2:4433", &tls_key, key, "30"];
    let joined = |before: &[&'static str]| [&["join"], before, &join[..]].concat();
    let remote = read(&joined(&["--key", "k"]));
    assert_eq!((remote.key, remote.mode), (Some("k".into()), "mode".into()));
    assert_eq!(remote.map, None);
    assert_eq!(remote.outcome, None);
    assert!(matches!(
        remote.server,
        PlayedServer::Remote { address, tick_hz, data: None, .. }
            if address == SocketAddr::from(([10, 0, 0, 2], 4433)) && tick_hz.get() == 30
    ));

    // The flags in any order, before and after the mode.
    let local = read(&[
        "local",
        "--server-orders",
        "1=a.toml",
        "mode",
        "--data",
        "d",
        "--server-bot",
        "2=builder",
        "--map",
        "lane",
        "--option",
        "start_money=50000",
        "--pick",
        "0:faction=china",
        "--team",
        "1=player_1",
        "--outcome",
        "stdout",
    ]);
    assert_eq!(local.map, MapName::parse("lane"));
    assert_eq!(local.outcome, Some(OutcomeArg::Stdout));
    let PlayedServer::Local(OwnServerArgs {
        bots,
        options,
        player_slot_picks,
        teams,
        data,
    }) = local.server
    else {
        panic!("a local server");
    };
    assert_eq!(options, ["start_money=50000".parse().unwrap()]);
    assert_eq!(player_slot_picks, ["0:faction=china".parse().unwrap()]);
    assert_eq!(teams, ["1=player_1".parse().unwrap()]);
    assert_eq!(data, PathBuf::from("d"));
    // The bots of the mode first, then the order scripts.
    let bots: Vec<(u32, BotArg)> = bots
        .into_iter()
        .map(|bot| (bot.player_slot.get(), bot.bot))
        .collect();
    let builder = BotArg::Mode(DeclaredName::new("builder").unwrap());
    let orders = BotArg::Orders(OrderFile::from(PathBuf::from("a.toml")));
    assert_eq!(bots, [(2, builder), (1, orders)]);

    let refusals: [(Vec<&str>, ErrorKind); 21] = [
        // A job is named: a mode alone is none, and no word at all shows the help as a refusal.
        (vec!["mode"], ErrorKind::InvalidSubcommand),
        (vec![], ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand),
        (vec!["--fast", "mode"], ErrorKind::UnknownArgument),
        // A local server needs its data directory, and takes no server's words.
        (vec!["local", "mode"], ErrorKind::MissingRequiredArgument),
        (
            vec!["local", "--data", "d", "mode", "10.0.0.2:4433"],
            ErrorKind::UnknownArgument,
        ),
        (
            vec!["local", "--data", "d", "--map", "3v3", "mode"],
            ErrorKind::ValueValidation,
        ),
        (
            vec!["local", "--data", "d", "--data", "e", "mode"],
            ErrorKind::ArgumentConflict,
        ),
        // An outcome goes to the standard output alone, which a console takes.
        (
            vec!["local", "--data", "d", "--outcome", "file", "mode"],
            ErrorKind::InvalidValue,
        ),
        (
            vec![
                "local",
                "--data",
                "d",
                "--outcome",
                "stdout",
                "--console",
                "stdio",
                "mode",
            ],
            ErrorKind::ArgumentConflict,
        ),
        // A join needs each of the server's words, and takes none past them, nor a bot, an
        // option or a pick of a local server's.
        (vec!["join", "mode"], ErrorKind::MissingRequiredArgument),
        (
            vec!["join", "mode", "10.0.0.2:4433"],
            ErrorKind::MissingRequiredArgument,
        ),
        (
            joined(&[]).into_iter().chain(["x"]).collect(),
            ErrorKind::UnknownArgument,
        ),
        (
            joined(&["--server-orders", "1=a.toml"]),
            ErrorKind::UnknownArgument,
        ),
        (
            joined(&["--server-bot", "1=builder"]),
            ErrorKind::UnknownArgument,
        ),
        (joined(&["--option", "a=1"]), ErrorKind::UnknownArgument),
        (
            joined(&["--pick", "0:faction=china"]),
            ErrorKind::UnknownArgument,
        ),
        (vec!["join", "--key"], ErrorKind::InvalidValue),
        (
            vec!["join", "--key", "a", "--key", "b", "mode"],
            ErrorKind::ArgumentConflict,
        ),
        // A report takes its folder, and no option of a session's.
        (vec!["report"], ErrorKind::MissingRequiredArgument),
        (
            vec!["report", "r", "--spectate"],
            ErrorKind::UnknownArgument,
        ),
        (
            vec!["report", "--map", "3v3", "r"],
            ErrorKind::UnknownArgument,
        ),
    ];
    for (args, kind) in refusals {
        assert_eq!(refused(&args).kind(), kind, "{args:?}");
    }
}

#[test]
fn a_report_names_its_mode_its_map_and_its_data_directory() {
    // A report the client wrote into its data directory's `reports`, of a player of the lane.
    // A lane match of 40 ticks, whose log the report holds, as a local match's report does.
    let mut fixed = FixedSession::new(TestMode::Lane.packages(), 1).start();
    for _ in 0..40 {
        fixed.step();
    }
    let mut log = Vec::new();
    fixed.game().session().log().encode(&mut log);
    let session = fixed.game().session().log().session_id();
    let test_dir = TestDir::new();
    let layout = ClientLayout::at(test_dir.path("client"));
    let dir = layout
        .create_report_dir(session, Tick::new(39))
        .unwrap()
        .dir;
    DurableFile::write(&dir.log(), &log).unwrap();
    let camera = ReportCamera {
        pivot: [3.5, -2.0],
        yaw: 0.25,
        pitch: 1.0,
        height: 24.0,
        tilt: 1.0,
        level: None,
        place: [3.5, 24.0, 12.0],
        forward: [0.0, -0.84, -0.54],
    };
    let facts = ReportFile {
        release: Version::ENGINE,
        mode: TestMode::Lane.packages().manifest().header.name.clone(),
        mode_dir: TestMode::Lane.dir(),
        map: TestMode::Lane.map(),
        session,
        tick: Tick::new(39),
        player_slot: Some(PlayerSlot::new(0)),
        selected: Vec::new(),
        camera,
        window: [1920, 1080],
    };
    dir.write_facts(&facts).unwrap();
    // It names the mode and the map its facts hold, a watching client of a new key, and a local
    // server of the data directory that holds it, which replays through its tick.
    let path = dir.path().to_str().unwrap();
    let opened = read(&["report", path]);
    assert_eq!(
        (opened.mode, opened.map, opened.key, opened.role),
        (
            TestMode::Lane.dir(),
            Some(TestMode::Lane.map()),
            None,
            RoleArg::Watch { teams: Vec::new() }
        )
    );
    assert_eq!(opened.server.camera(), Some(&camera));
    let PlayedServer::Replay { through, data, .. } = opened.server else {
        panic!("a replay");
    };
    assert_eq!((through, data), (Tick::new(39), test_dir.path("client")));
    // A data directory the line names is the one it takes; a report of no facts is refused.
    let named = read(&["report", "--data", "elsewhere", path]);
    let PlayedServer::Replay { data, .. } = named.server else {
        panic!("a replay");
    };
    assert_eq!(data, PathBuf::from("elsewhere"));
    let missing = line(&["report", test_dir.path("nothing").to_str().unwrap()]).unwrap();
    assert!(matches!(session_of(missing), Err(ArgsError::Report(_))));
}

#[test]
fn a_value_its_parser_refuses_gives_that_parsers_error_and_the_help_is_no_refusal() {
    let (key, tls_key) = (KEY, tls_key());
    let bot = |flag: &str, text: &str| {
        let error = invalid(&["local", "--data", "d", flag, text, "mode"]);
        error
            .source()
            .and_then(|error| error.downcast_ref())
            .cloned()
    };
    assert_eq!(
        bot("--server-orders", "a.toml"),
        Some(PlayerSlotBotArgError::NotPair("a.toml".to_owned()))
    );
    assert_eq!(
        bot("--server-bot", "1=a.toml"),
        Some(PlayerSlotBotArgError::Name("a.toml".to_owned()))
    );
    let wrong_tls_key = invalid(&["join", "mode", "10.0.0.2:4433", "03", key, "30"]);
    assert_eq!(
        wrong_tls_key
            .source()
            .and_then(|error| error.downcast_ref()),
        Some(&NotHex)
    );
    let source = |args: &[&str]| invalid(args).source().map(ToString::to_string);
    let address = |address: &str| {
        invalid(&["join", "mode", address, &tls_key, key, "30"])
            .source()
            .and_then(|error| error.downcast_ref::<ServerAddressError>())
            .cloned()
    };
    assert!(matches!(
        address("nowhere"),
        Some(ServerAddressError::Syntax(_))
    ));
    assert_eq!(
        address("0.0.0.0:4433"),
        Some(ServerAddressError::Unspecified)
    );
    assert_eq!(address("[::]:4433"), Some(ServerAddressError::Unspecified));
    assert_eq!(address("10.0.0.2:0"), Some(ServerAddressError::NoPort));
    assert_eq!(
        source(&["join", "mode", "10.0.0.2:4433", &tls_key, key, "0"]).as_deref(),
        Some("number would be zero for non-zero type")
    );

    // The help, of the client or of a job of its, and the version are no refusal: clap writes
    // them to standard output, and the client exits with success.
    for (flags, kind) in [
        (&["--help"][..], ErrorKind::DisplayHelp),
        (&["local", "--help"], ErrorKind::DisplayHelp),
        (&["--version"], ErrorKind::DisplayVersion),
    ] {
        let shown = refused(flags);
        assert_eq!(shown.kind(), kind);
        assert!(!shown.use_stderr() && shown.exit_code() == 0, "{flags:?}");
    }
    assert!(refused(&["--fast", "mode"]).use_stderr());
}

#[test]
fn a_spectator_watches_a_remote_or_a_local_server_and_names_teams_only_as_one() {
    let (key, tls_key) = (KEY, tls_key());
    let remote = ["mode", "10.0.0.2:4433", &tls_key, key, "30"];
    let watch = |flags: &[&str]| line(&[&["join"], flags, &remote[..]].concat());
    let spectator =
        session_of(watch(&["--spectate", "--watch", "west", "--watch", "east"]).unwrap()).unwrap();
    let names = |names: &[&str]| -> Vec<DeclaredName> {
        names
            .iter()
            .map(|name| DeclaredName::new(name).unwrap())
            .collect()
    };
    assert_eq!(
        spectator.role,
        RoleArg::Watch {
            teams: names(&["west", "east"])
        }
    );
    // A player, with neither.
    let player = session_of(watch(&[]).unwrap()).unwrap();
    assert_eq!(player.role, RoleArg::Play);
    // A team named with no spectator, a spectator that is a bot, and no team's name.
    for (flags, kind) in [
        (&["--watch", "west"][..], ErrorKind::MissingRequiredArgument),
        (
            &["--spectate", "--bot", "b.toml"],
            ErrorKind::ArgumentConflict,
        ),
        (
            &["--spectate", "--watch", "West"],
            ErrorKind::ValueValidation,
        ),
    ] {
        assert_eq!(watch(flags).unwrap_err().kind(), kind, "{flags:?}");
    }

    // A local server's watcher leaves slot 0 to a bot, which a player keeps for itself; it sees
    // every unit, and names no team.
    let local = [
        "local",
        "--data",
        "d",
        "--server-orders",
        "0=a.toml",
        "mode",
    ];
    let watcher = read(&[&local[..], &["--spectate"]].concat());
    let PlayedServer::Local(OwnServerArgs { bots, .. }) = watcher.server else {
        panic!("a local server");
    };
    assert_eq!(watcher.role, RoleArg::Watch { teams: Vec::new() });
    assert_eq!(bots[0].player_slot, PlayerSlot::new(0));
    assert!(matches!(
        session_of(line(&local).unwrap()),
        Err(ArgsError::ClientPlayerSlot)
    ));
    // A host's line names what a local one does, the slots its session waits for and its port,
    // the OS's by default; it keeps slot 0 for its player too.
    let host = |more: &[&'static str]| [&["host", "--data", "d", "mode"], more].concat();
    let hosted = read(&host(&[
        "--wait", "1", "--wait", "3", "--port", "4433", "--team", "1=b",
    ]));
    let PlayedServer::Hosted {
        server,
        waits,
        port,
    } = hosted.server
    else {
        panic!("a hosted server");
    };
    assert_eq!(waits, [PlayerSlot::new(1), PlayerSlot::new(3)]);
    assert_eq!(port, 4433);
    assert_eq!(server.data, PathBuf::from("d"));
    assert_eq!(server.teams, ["1=b".parse().unwrap()]);
    assert_eq!(hosted.mode, PathBuf::from("mode"));
    let PlayedServer::Hosted { waits, port, .. } = read(&host(&[])).server else {
        panic!("a hosted server");
    };
    assert_eq!((waits, port), (Vec::new(), 0));
    assert!(matches!(
        session_of(line(&host(&["--server-bot", "0=builder"])).unwrap()),
        Err(ArgsError::ClientPlayerSlot)
    ));
    assert_eq!(
        refused(&host(&["--wait", "one"])).kind(),
        ErrorKind::ValueValidation
    );
    let team = refused(&[&local[..], &["--spectate", "--watch", "west"]].concat());
    assert_eq!(team.kind(), ErrorKind::UnknownArgument);
}

#[test]
fn a_role_resolves_its_team_names_in_the_mode() {
    // The lane's teams are the west, 0, and the east, 1.
    let packages = TestMode::Lane.packages();
    let watch = |names: &[&str]| RoleArg::Watch {
        teams: names
            .iter()
            .map(|name| DeclaredName::new(name).unwrap())
            .collect(),
    };
    let watching = |teams: &[u8]| {
        Ok(JoinRole::Watch {
            teams: teams.iter().copied().map(Team::new).collect(),
        })
    };
    assert_eq!(RoleArg::Play.resolve(&packages), Ok(JoinRole::Play));
    assert_eq!(
        watch(&[]).resolve(&packages),
        Ok(JoinRole::Watch {
            teams: TeamSet::ALL
        })
    );
    assert_eq!(watch(&["east"]).resolve(&packages), watching(&[1]));
    assert_eq!(
        watch(&["east", "west"]).resolve(&packages),
        watching(&[0, 1])
    );
    assert_eq!(
        watch(&["west", "north"]).resolve(&packages),
        Err(UnknownTeam(DeclaredName::new("north").unwrap()))
    );
}
