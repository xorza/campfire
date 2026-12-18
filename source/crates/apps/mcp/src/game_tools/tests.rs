use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use campfire_console::Output;
use campfire_platform::ExecutableName;
use campfire_store::InputFile;
use campfire_store::internals::TestDir;
use campfire_test_packages::TestMode;

use crate::fake_games::{self, FakeGame};
use crate::game_kind::BuildProfile;
use crate::game_limits::GameLimits;
use crate::games::Launched;
use crate::process_exit::ProcessExit;
use crate::test_client::{ClientOpening, TestClient};
use crate::tool::Tool;

use super::*;

/// The workspace's target directory, where the build of the tests put the binaries, as no build of
/// the workspace names another; the tests' own binaries may lie in a build directory apart.
fn target() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../target")
}

/// A tool as the tests read it from `tools/list`.
#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListedTool {
    name: String,
    title: String,
    input_schema: JsonValue,
    annotations: ListedHints,
    #[serde(rename = "_meta")]
    meta: ListedMeta,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListedHints {
    title: String,
    read_only_hint: bool,
    destructive_hint: bool,
    idempotent_hint: bool,
    open_world_hint: bool,
}

#[derive(Debug, serde::Deserialize)]
struct ListedMeta {
    #[serde(rename = "anthropic/maxResultSizeChars")]
    max_result_size_chars: u32,
}

#[derive(Debug, serde::Deserialize)]
struct Listed {
    tools: Vec<ListedTool>,
}

#[test]
fn the_tools_list_in_one_order_with_their_hints_under_both_openings() {
    let names = [
        "game_start",
        "game_stop",
        "game_events",
        "game_vitals",
        "sim_status",
        "sim_units",
        "sim_run",
        "sim_pace",
        "view_screenshot",
        "view_camera",
    ];
    let reads = [
        "game_events",
        "game_vitals",
        "sim_status",
        "sim_units",
        "view_screenshot",
    ];
    let repeats = [
        "game_stop",
        "game_events",
        "game_vitals",
        "sim_status",
        "sim_units",
        "sim_pace",
        "view_screenshot",
        "view_camera",
    ];
    for opening in [ClientOpening::Handshake, ClientOpening::Stateless] {
        let games = Arc::new(Games::new(target(), None, GameLimits::DEFAULT));
        let mut client = TestClient::open(games, opening);
        let listed = client.request("tools/list", "{}");
        let listed: Listed = listed.result.unwrap().read().unwrap();
        let listed_names: Vec<&str> = listed.tools.iter().map(|tool| tool.name.as_str()).collect();
        assert_eq!(listed_names, names, "{opening:?}");
        for tool in &listed.tools {
            let name = tool.name.as_str();
            let hints = &tool.annotations;
            assert_eq!(hints.title, tool.title, "{name}");
            assert_eq!(hints.read_only_hint, reads.contains(&name), "{name}");
            assert_eq!(hints.idempotent_hint, repeats.contains(&name), "{name}");
            assert!(!hints.destructive_hint, "{name}");
            assert!(!hints.open_world_hint, "{name}");
            assert_eq!(tool.meta.max_result_size_chars, Tool::RESULT_CHARS);
            // The schema is JSON Schema 2020-12's, of an object, with no title of its type's.
            let schema = &tool.input_schema;
            assert_eq!(schema.text("type"), Some("object"), "{name}");
            assert_eq!(
                schema.text("$schema"),
                Some("https://json-schema.org/draft/2020-12/schema"),
                "{name}"
            );
            assert_eq!(schema.text("title"), None, "{name}");
        }
        // The schemas derive from the console's types: a run's end and a table's units.
        let schema = |name: &str| {
            let tool = listed.tools.iter().find(|tool| tool.name == name).unwrap();
            tool.input_schema.to_string()
        };
        assert!(
            schema("sim_run").contains("script_failure"),
            "{}",
            schema("sim_run")
        );
        assert!(
            schema("sim_units").contains("player_slot"),
            "{}",
            schema("sim_units")
        );
        // No game runs, and a call of one says so; an unknown tool names the nearest.
        assert_eq!(
            client.call("sim_status", "{}"),
            ("no game runs; start one with game_start".to_owned(), true)
        );
        let unknown = client.request("tools/call", r#"{"name":"sim_statu"}"#);
        let unknown = unknown.error.unwrap();
        assert_eq!(unknown.code, -32602);
        assert!(
            unknown
                .message
                .starts_with("no tool sim_statu; the nearest are [\"sim_status\""),
            "{}",
            unknown.message
        );
        // Arguments that do not read fail the call, which says why.
        let (wrong, failed) = client.call("sim_units", r#"{"first":"one"}"#);
        assert!(
            failed && wrong.starts_with("the call's arguments do not read: invalid type"),
            "{wrong}"
        );
    }
}

#[test]
fn a_status_of_a_server_under_its_console_and_its_exit_fail_their_calls() {
    let test_dir = TestDir::new();
    let target = target();
    let server = target
        .join("debug")
        .join(ExecutableName::of("campfire-server"));
    let games = Arc::new(Games::new(target, None, GameLimits::DEFAULT));
    let mut client = TestClient::open(Arc::clone(&games), ClientOpening::Stateless);
    let lane = TestMode::Lane.dir();
    let args: Vec<OsString> = vec![
        "--data".into(),
        test_dir.path("data").into(),
        "--no-port-map".into(),
        lane.into(),
        "127.0.0.1:0".into(),
    ];
    let launched = games
        .launch(&server, &args, &CallCancel::default())
        .unwrap();
    assert_eq!(launched.opening.role, GameRole::Server);
    assert_eq!(launched.opening.fingerprint, Output::fingerprint());
    // The only game needs no handle; its lobby has no tick.
    let (status, failed) = client.call("sim_status", "{}");
    assert!(
        !failed && status.starts_with("before tick 0, lobby"),
        "{status}"
    );
    let named = format!(r#"{{"handle":{}}}"#, launched.handle);
    assert_eq!(client.call("sim_status", &named).0, status);
    let (unknown, failed) = client.call("sim_status", r#"{"handle":99}"#);
    assert!(
        failed && unknown.contains("no game has the handle 99"),
        "{unknown}"
    );
    // A run is a local match's: the dedicated server refuses it.
    let (refused, failed) = client.call("sim_run", r#"{"to":{"tick":5}}"#);
    assert!(failed && refused.contains("NotLocal"), "{refused}");
    // Its stop closes its input, and it exits as a stop's signal makes it.
    let (stopped, failed) = client.call("game_stop", "{}");
    assert!(!failed && stopped.ends_with("exit code 130"), "{stopped}");
    assert!(client.call("sim_status", "{}").1);

    // A server that fails its load exits after its opening: a call fails with its status.
    let broken: Vec<OsString> = vec![
        "--data".into(),
        test_dir.path("broken").into(),
        "--no-port-map".into(),
        test_dir.path("no-mode").into(),
        "127.0.0.1:0".into(),
    ];
    games
        .launch(&server, &broken, &CallCancel::default())
        .unwrap();
    let (exited, failed) = client.call("sim_status", "{}");
    assert!(
        failed && exited.starts_with("the game exited, exit code 1"),
        "{exited}"
    );
}

/// The game `fake`, launched by `games`.
fn launch(games: &Games, fake: FakeGame) -> Result<Launched, GameFailure> {
    games.launch(&fake_games::binary(), &fake.args(), &CallCancel::default())
}

#[test]
fn a_game_of_other_types_is_refused_and_a_line_that_is_no_reply_is_read_past() {
    let games = Arc::new(Games::new(target(), None, GameLimits::DEFAULT));
    let refused = launch(&games, FakeGame::OfOtherTypes);
    let Err(GameFailure::Fingerprint { server, .. }) = refused else {
        panic!("{refused:?}");
    };
    assert_eq!(server, Output::fingerprint());

    // A dependency's print and a line of no UTF-8 are read past alike.
    let mut client = TestClient::open(Arc::clone(&games), ClientOpening::Handshake);
    for fake in [FakeGame::Strays, FakeGame::WritesOtherBytes] {
        launch(&games, fake).unwrap();
        assert_eq!(
            client.call("sim_status", "{}"),
            (
                "after tick 41, running, 30 ticks a second\nplayer slot 0: gold 7\nscript \
                 failures: 1, the latest at tick 3, on_think: no"
                    .to_owned(),
                false
            ),
            "{fake:?}"
        );
        let (stopped, failed) = client.call("game_stop", "{}");
        assert!(!failed && stopped.ends_with("exit code 0"), "{stopped}");
    }
}

#[test]
fn a_run_sends_its_count_of_ticks_as_it_reads() {
    let games = Arc::new(Games::new(target(), None, GameLimits::DEFAULT));
    let mut client = TestClient::open(Arc::clone(&games), ClientOpening::Stateless);
    launch(&games, FakeGame::RunsItsCount).unwrap();
    // The game counts from the tick its run starts at: a sum here would pass a `u64`.
    assert_eq!(
        client.call("sim_run", r#"{"to":{"ticks":18446744073709551615}}"#),
        (
            "paused after tick 18446744073709551615: it ran its tick".to_owned(),
            false
        )
    );
}

#[test]
fn a_game_that_fails_its_start_names_its_standard_error_and_a_full_table_takes_none() {
    let one = GameLimits {
        games: 1,
        ..GameLimits::DEFAULT
    };
    let games = Games::new(target(), None, one);
    let failed = launch(&games, FakeGame::FailsItsStart);
    let Err(GameFailure::Exited { status, errors }) = failed else {
        panic!("{failed:?}");
    };
    assert_eq!(status, ProcessExit::Code(2));
    // It ran in the workspace's `source`, the parent of its target directory, whence a command
    // line's paths are read: three folders over this crate's.
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let source = manifest.ancestors().nth(3).unwrap();
    assert_eq!(
        errors,
        format!("error: no such mode in {}", source.display())
    );

    // A game that failed took no room; a game that runs takes the one there is.
    let first = launch(&games, FakeGame::IsSilent).unwrap();
    let full = launch(&games, FakeGame::IsSilent).unwrap_err();
    assert_eq!(
        full.to_string(),
        format!(
            "as many games run as this server holds, [{}]; stop one with game_stop",
            first.handle
        )
    );
    games.stop(None).unwrap();
    launch(&games, FakeGame::IsSilent).unwrap();
    // Stopped as the server stops, the table takes no more games.
    games.stop_all();
    assert!(matches!(games.get(None), Err(GameFailure::NoGame)));
    assert!(matches!(
        launch(&games, FakeGame::IsSilent),
        Err(GameFailure::Closed)
    ));
}

#[test]
fn a_cut_table_names_the_rows_it_left() {
    let table = |first, shown| UnitTable {
        text: "tick 9\nid\n 0\n 1\n\n".to_owned(),
        selected: 5,
        first,
        shown,
    };
    assert_eq!(
        GameTools::table_text(&table(1, 2)),
        "tick 9\nid\n 0\n 1\nrows 1 to 3 of 5; 2 more from first = 3; narrow the units by \
         player_slot, team, type, ids or state"
    );
    // A page of the last rows names none more; a whole table names nothing.
    assert_eq!(
        GameTools::table_text(&table(3, 2)),
        "tick 9\nid\n 0\n 1\nrows 3 to 5 of 5; narrow the units by player_slot, team, type, ids \
         or state"
    );
    assert_eq!(GameTools::table_text(&table(0, 5)), "tick 9\nid\n 0\n 1");
}

#[test]
fn a_vitals_table_says_what_its_columns_are_and_an_empty_ring_when_the_first_comes() {
    let table = |shown, held| VitalsTable {
        text: "vital  0\nframe  7\n".to_owned(),
        shown,
        held,
    };
    assert_eq!(
        GameTools::vitals_text("after tick 4", &table(1, 3)),
        "after tick 4: the latest 1 of the 3 samples held, one a second, each column headed by \
         how many samples before the latest it is\nvital  0\nframe  7"
    );
    assert_eq!(
        GameTools::vitals_text("before tick 0", &table(0, 0)),
        "before tick 0: no sample yet; the first comes a second after the game's first frame"
    );
}

/// The project's `.mcp.json`, as Claude Code reads it.
#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct McpFile {
    mcp_servers: BTreeMap<String, McpServer>,
}

#[derive(Debug, serde::Deserialize)]
struct McpServer {
    command: String,
}

/// The workspace's `.cargo/config.toml`: its aliases, each as the words cargo runs.
#[derive(Debug, serde::Deserialize)]
struct CargoConfig {
    alias: BTreeMap<String, Vec<String>>,
}

#[test]
fn the_projects_mcp_file_names_the_server_its_alias_builds() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mcp = InputFile::read_text(&source.join("../.mcp.json"), 1 << 16).unwrap();
    let mcp: McpFile = Json::parse(&mcp).unwrap();
    // Claude Code sets the project's directory in the server's environment alone, so the
    // command defaults it, and the server finds the workspace by its own path.
    assert_eq!(
        mcp.mcp_servers["campfire"].command,
        "${CLAUDE_PROJECT_DIR:-.}/source/target/release-dev/campfire-mcp"
    );
    let config = InputFile::read_text(&source.join(".cargo/config.toml"), 1 << 16).unwrap();
    let config: CargoConfig = campfire_codec::Toml::parse(&config).unwrap();
    let build = |name: &str| config.alias[name].join(" ");
    assert_eq!(build("mcp"), "build --profile release-dev -p campfire-mcp");
    // Both games build in one build, so they share every unit.
    for profile in [BuildProfile::Fast, BuildProfile::Checked] {
        let words = &config.alias[profile.command()];
        assert_eq!(words[0], "build");
        let built: Vec<&str> = (words.windows(2))
            .filter(|pair| pair[0] == "-p")
            .map(|pair| pair[1].as_str())
            .collect();
        assert_eq!(built, ["campfire-client", "campfire-server"]);
    }
    // The games it starts build in the profiles whose directories it reads.
    assert_eq!(
        GameKind::Client.binary(Path::new("t"), BuildProfile::Fast),
        Path::new("t/release-dev").join(ExecutableName::of("campfire-client"))
    );
    assert_eq!(
        GameKind::Server.binary(Path::new("t"), BuildProfile::Checked),
        Path::new("t/debug").join(ExecutableName::of("campfire-server"))
    );
    assert!(build(BuildProfile::Fast.command()).contains("--profile release-dev"));
    assert!(!build(BuildProfile::Checked.command()).contains("--profile"));
}
