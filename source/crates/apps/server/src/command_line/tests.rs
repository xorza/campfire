use std::error::Error;
use std::ffi::OsString;

use campfire_common::{DeclaredName, PlayerSlot};
use campfire_host::{BotArg, PlayerSlotBotArgError};
use campfire_mode::OptionValueError;
use clap::error::ErrorKind;

use super::*;

fn read(args: &[&str]) -> Result<Args, clap::Error> {
    CommandLine::try_parse_from(["campfire-server"].iter().chain(args).map(OsString::from))
        .map(Args::from)
}

#[test]
fn the_command_line_reads_its_flags_in_any_order_or_its_flaw() {
    let args = read(&[
        "--server-orders",
        "1=bot.toml",
        "--server-bot",
        "0=attacker",
        "--grace",
        "5",
        "--data",
        "d",
        "mode",
        "--takeover",
        "takeover.toml",
        "0.0.0.0:4433",
        "--restore-window",
        "9",
        "--map",
        "lane",
        "--option",
        "start_money=50000",
        "--no-port-map",
        "--console",
        "stdio",
        "--relay",
        "wss://relay.example",
        "--listed-address",
        "203.0.113.7:4433",
        "--relay",
        "ws://127.0.0.1:7000",
    ])
    .unwrap();
    assert_eq!(args.data, PathBuf::from("d"));
    assert_eq!(args.times, SessionTimes::new(5, 9));
    // The bots of the mode first, then the order scripts.
    let attacker = BotArg::Mode(DeclaredName::new("attacker").unwrap());
    let orders = BotArg::Orders(OrderFile::from(PathBuf::from("bot.toml")));
    let bots: Vec<(PlayerSlot, BotArg)> = args
        .bots
        .into_iter()
        .map(|bot| (bot.player_slot, bot.bot))
        .collect();
    assert_eq!(
        bots,
        [(PlayerSlot::new(0), attacker), (PlayerSlot::new(1), orders)]
    );
    assert_eq!(
        args.takeover,
        Some(OrderFile::from(PathBuf::from("takeover.toml")))
    );
    assert_eq!(args.mode, PathBuf::from("mode"));
    assert_eq!(args.map, MapName::parse("lane"));
    assert_eq!(args.options, ["start_money=50000".parse().unwrap()]);
    assert_eq!(args.address, SocketAddr::from(([0, 0, 0, 0], 4433)));
    assert!(!args.port_map);
    assert_eq!(args.console, Some(ConsoleArg::Stdio));
    let listing = args.listing.unwrap();
    let relays: Vec<&str> = listing.relays.iter().map(RelayUrl::as_str).collect();
    assert_eq!(relays, ["wss://relay.example", "ws://127.0.0.1:7000"]);
    assert_eq!(
        listing.address,
        Some(SocketAddr::from(([203, 0, 113, 7], 4433)))
    );
    // A relay alone lists by the address the server listens on.
    let relay = read(&[
        "--data",
        "d",
        "--relay",
        "wss://r.example",
        "mode",
        "1.2.3.4:5",
    ]);
    let relay = relay.unwrap().listing.unwrap();
    assert_eq!(relay.address, None);
    assert!(relay.check().is_ok());
    // The most relays a session is listed on, and one past.
    let relays = |count: usize| {
        let mut args = vec!["--data", "d", "mode", "1.2.3.4:5"];
        args.extend(["--relay", "wss://r.example"].repeat(count));
        read(&args).unwrap().listing.unwrap()
    };
    assert!(relays(MOST_RELAYS).check().is_ok());
    assert!(matches!(
        relays(MOST_RELAYS + 1).check(),
        Err(LaunchError::Relays { given: 17 })
    ));
    // The defaults, with no flag but `--data`.
    let plain = read(&["--data", "d", "mode", "0.0.0.0:4433"]).unwrap();
    assert_eq!(plain.times, SessionTimes::DEFAULT);
    assert!(plain.bots.is_empty() && plain.takeover.is_none() && plain.map.is_none());
    assert!(plain.options.is_empty());
    assert!(plain.port_map);
    assert_eq!(plain.console, None);
    assert!(plain.listing.is_none());

    let refused = |args: &[&str]| read(args).unwrap_err();
    for (args, kind) in [
        (
            &["--data", "d", "--bot", "1=bot.toml", "mode", "0.0.0.0:4433"][..],
            ErrorKind::UnknownArgument,
        ),
        (
            &["--data", "d", "--data", "e", "mode", "0.0.0.0:4433"],
            ErrorKind::ArgumentConflict,
        ),
        (
            &["mode", "0.0.0.0:4433"],
            ErrorKind::MissingRequiredArgument,
        ),
        (&["--data"], ErrorKind::InvalidValue),
        (
            &["--data", "d", "--map", "Lane", "mode", "0.0.0.0:4433"],
            ErrorKind::ValueValidation,
        ),
        (&["--data", "d", "mode"], ErrorKind::MissingRequiredArgument),
        (
            &["--data", "d", "--no-port-map=yes", "mode", "0.0.0.0:4433"],
            ErrorKind::TooManyValues,
        ),
        (
            &["--data", "d", "mode", "0.0.0.0:4433", "x"],
            ErrorKind::UnknownArgument,
        ),
        (
            &["--data", "d", "--console", "socket", "mode", "0.0.0.0:4433"],
            ErrorKind::InvalidValue,
        ),
        // A listed address with no relay to list it on.
        (
            &[
                "--data",
                "d",
                "--listed-address",
                "1.2.3.4:5",
                "mode",
                "0.0.0.0:4433",
            ],
            ErrorKind::MissingRequiredArgument,
        ),
    ] {
        assert_eq!(refused(args).kind(), kind, "{args:?}");
    }

    // A value its parser refuses gives that parser's error as the source.
    let invalid = |args: &[&str]| {
        let error = refused(args);
        assert_eq!(error.kind(), ErrorKind::ValueValidation, "{args:?}");
        error
    };
    let source = |args: &[&str]| invalid(args).source().map(ToString::to_string);
    assert_eq!(
        source(&["--data", "d", "--grace", "soon", "mode", "0.0.0.0:4433"]).as_deref(),
        Some("invalid digit found in string")
    );
    assert_eq!(
        source(&["--data", "d", "mode", "nowhere"]).as_deref(),
        Some("invalid socket address syntax")
    );
    let bot = |flag: &str, value: &str| {
        let error = invalid(&["--data", "d", flag, value, "mode", "0.0.0.0:4433"]);
        let source = error.source().and_then(|error| error.downcast_ref());
        source.cloned()
    };
    let not_pair = PlayerSlotBotArgError::NotPair("1".to_owned());
    assert_eq!(bot("--server-orders", "1"), Some(not_pair.clone()));
    assert_eq!(bot("--server-bot", "1"), Some(not_pair));
    let name = PlayerSlotBotArgError::Name("Attacker".to_owned());
    assert_eq!(bot("--server-bot", "1=Attacker"), Some(name));
    let relay = invalid(&[
        "--data",
        "d",
        "--relay",
        "https://r.example",
        "mode",
        "0.0.0.0:4433",
    ]);
    assert_eq!(
        relay.source().map(ToString::to_string).as_deref(),
        Some(
            "\"https://r.example\" is no relay's address: wss:// or ws://, a host, and a port of its own"
        )
    );
    let option = invalid(&["--data", "d", "--option", "money", "mode", "0.0.0.0:4433"]);
    assert_eq!(
        option.source().and_then(|error| error.downcast_ref()),
        Some(&OptionValueError::NoValue)
    );

    // The help is no refusal: clap writes it to standard output, and the server exits with
    // success.
    let help = refused(&["--help"]);
    assert_eq!(help.kind(), ErrorKind::DisplayHelp);
    assert!(!help.use_stderr() && help.exit_code() == 0);
}

#[test]
fn the_command_line_reads_the_hosts_visibility_or_its_flaw() {
    let args = read(&[
        "--data",
        "d",
        "--visibility",
        "inventory=allies,spectators",
        "--spectators",
        "3",
        "mode",
        "0.0.0.0:4433",
        "--visibility",
        "spectators=teams",
    ])
    .unwrap();
    assert_eq!(
        args.host,
        HostVisibility {
            settings: vec![
                "inventory=allies,spectators".parse().unwrap(),
                "spectators=teams".parse().unwrap(),
            ],
            max_spectators: Some(3),
        }
    );
    // None unless the host says, and no spectator; a most of 0 it says is one it asks.
    let plain = read(&["--data", "d", "mode", "0.0.0.0:4433"]).unwrap();
    assert_eq!(plain.host, HostVisibility::default());
    let none = read(&["--data", "d", "--spectators", "0", "mode", "0.0.0.0:4433"]).unwrap();
    assert_eq!(none.host.max_spectators, Some(0));
    assert_ne!(none.host, HostVisibility::default());
    for args in [
        &[
            "--data",
            "d",
            "--visibility",
            "inventory=owner",
            "mode",
            "0.0.0.0:4433",
        ][..],
        &[
            "--data",
            "d",
            "--visibility",
            "inventory",
            "mode",
            "0.0.0.0:4433",
        ],
        &[
            "--data",
            "d",
            "--spectators",
            "many",
            "mode",
            "0.0.0.0:4433",
        ],
    ] {
        assert_eq!(
            read(args).unwrap_err().kind(),
            ErrorKind::ValueValidation,
            "{args:?}"
        );
    }
}
