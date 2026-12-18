use std::cell::RefCell;
use std::path::PathBuf;

use campfire_threads::internals::Spin;

use crate::fake_games::{self, FakeGame};
use crate::game_limits::GameLimits;
use crate::games::Games;
use crate::test_client::{ClientOpening, TestClient, TestReply};

use super::*;

fn games() -> Arc<Games> {
    let target = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../target");
    Arc::new(Games::new(target, None, GameLimits::DEFAULT))
}

/// The data of an error of a revision the server does not speak.
#[derive(Debug, serde::Deserialize)]
struct UnsupportedData {
    supported: Vec<String>,
    requested: String,
}

/// The code and message of `reply`'s error.
fn error(reply: &TestReply) -> (i32, &str) {
    let error = reply.error.as_ref().expect("an error");
    (error.code, error.message.as_str())
}

#[test]
fn initialize_answers_the_revision_asked_or_its_latest_with_a_handshake() {
    let mut client = TestClient::unopened(games(), ClientOpening::Handshake);
    let opened = |id: i64, version: &str| {
        format!(
            r#"{{"jsonrpc":"2.0","id":{id},"result":{{"protocolVersion":"{version}","capabilities":{{"tools":{{"listChanged":false}}}},"serverInfo":{{"name":"campfire","version":"{}"}},"instructions":{}}}}}"#,
            env!("CARGO_PKG_VERSION"),
            Json::write(McpServer::INSTRUCTIONS)
        )
    };
    // A revision it speaks is the answer; one it does not, or 2026-07-28, which has no handshake,
    // gives the latest with one.
    for (asked, answered) in [
        ("2025-06-18", "2025-06-18"),
        ("2024-11-05", "2024-11-05"),
        ("2026-07-28", "2025-11-25"),
        ("1999-01-01", "2025-11-25"),
    ] {
        let id = client.ask("initialize", &format!(r#"{{"protocolVersion":"{asked}"}}"#));
        assert_eq!(client.line(), opened(id, answered), "{asked}");
    }
    // The revision the handshake opened is the one a request of no `_meta` speaks: no type of
    // result before 2026-07-28.
    let ping = client.ask("ping", "{}");
    assert_eq!(
        client.line(),
        format!(r#"{{"jsonrpc":"2.0","id":{ping},"result":{{}}}}"#)
    );
    let failed = client.request("initialize", "{}");
    let (code, message) = error(&failed);
    assert_eq!(code, -32602);
    assert!(
        message.starts_with("the params do not read: missing field `protocolVersion`"),
        "{message}"
    );
}

#[test]
fn discovery_and_each_request_of_2026_07_28_name_their_revision() {
    let mut client = TestClient::unopened(games(), ClientOpening::Stateless);
    // A request of 2026-07-28 needs no handshake; its result names its type.
    let ping = client.ask("ping", "{}");
    assert_eq!(
        client.line(),
        format!(r#"{{"jsonrpc":"2.0","id":{ping},"result":{{"resultType":"complete"}}}}"#)
    );
    // With no handshake and no `_meta`, a request names no revision.
    client.send(r#"{"jsonrpc":"2.0","id":"a","method":"ping"}"#);
    let reply = client.reply();
    assert_eq!(reply.id, Some(RpcId::Text("a".to_owned())));
    assert_eq!(
        error(&reply),
        (
            -32602,
            "the request names no revision of MCP: open with initialize, or name it in _meta's \
             io.modelcontextprotocol/protocolVersion"
        )
    );
    let discover = client.ask("server/discover", "{}");
    assert_eq!(
        client.line(),
        format!(
            r#"{{"jsonrpc":"2.0","id":{discover},"result":{{"supportedVersions":["2024-11-05","2025-03-26","2025-06-18","2025-11-25","2026-07-28"],"capabilities":{{"tools":{{"listChanged":false}}}},"instructions":{},"_meta":{{"io.modelcontextprotocol/serverInfo":{{"name":"campfire","version":"{}"}}}},"resultType":"complete","ttlMs":0,"cacheScope":"private"}}}}"#,
            Json::write(McpServer::INSTRUCTIONS),
            env!("CARGO_PKG_VERSION")
        )
    );
    let listed = client.request("tools/list", "{}").result.unwrap();
    assert_eq!(listed.text("resultType"), Some("complete"));
    assert_eq!(listed.text("cacheScope"), Some("private"));

    // A revision it does not speak fails with those it does; 2026-07-28 asks for the client's
    // capabilities.
    let ask = |client: &mut TestClient, meta: &str| {
        client.send(&format!(
            r#"{{"jsonrpc":"2.0","id":9,"method":"tools/list","params":{{"_meta":{meta}}}}}"#
        ));
        client.reply()
    };
    let unsupported = ask(
        &mut client,
        r#"{"io.modelcontextprotocol/protocolVersion":"2099-01-01","io.modelcontextprotocol/clientCapabilities":{}}"#,
    );
    assert_eq!(
        error(&unsupported),
        (-32022, "unsupported protocol version 2099-01-01")
    );
    let data: UnsupportedData = unsupported.error.unwrap().data.unwrap().read().unwrap();
    assert_eq!(
        data.supported,
        [
            "2024-11-05",
            "2025-03-26",
            "2025-06-18",
            "2025-11-25",
            "2026-07-28"
        ]
    );
    assert_eq!(data.requested, "2099-01-01");
    let no_capabilities = ask(
        &mut client,
        r#"{"io.modelcontextprotocol/protocolVersion":"2026-07-28"}"#,
    );
    assert_eq!(
        error(&no_capabilities),
        (
            -32602,
            "the request's _meta names no io.modelcontextprotocol/clientCapabilities"
        )
    );
    // An earlier revision named in `_meta` needs no handshake, and its results no type.
    let earlier = ask(
        &mut client,
        r#"{"io.modelcontextprotocol/protocolVersion":"2025-11-25"}"#,
    );
    assert_eq!(earlier.result.unwrap().text("resultType"), None);
}

#[test]
fn a_message_that_is_no_request_fails_and_a_notification_is_read_past() {
    let mut client = TestClient::open(games(), ClientOpening::Handshake);
    client.send("{");
    let parse = client.reply();
    assert_eq!(parse.id, None);
    assert_eq!(error(&parse).0, -32700);
    assert!(
        error(&parse).1.starts_with("the line is no JSON: "),
        "{parse:?}"
    );
    // A line of no UTF-8 is a line all the same, which fails alone.
    client.send_bytes(&[0xff, b'{']);
    let no_text = client.reply();
    assert_eq!(no_text.id, None);
    assert_eq!(error(&no_text), (-32700, "the line is no UTF-8"));
    client.send(r#"{"jsonrpc":"1.0","id":3,"method":"ping"}"#);
    let invalid = client.reply();
    assert_eq!(invalid.id, Some(RpcId::Number(3)));
    assert_eq!(error(&invalid).0, -32600);
    assert_eq!(
        error(&client.request("tools/delete", "{}")),
        (-32601, "no method tools/delete")
    );
    // A notification the server does not know, and a response, get no reply: the next is the
    // ping's.
    client.send(r#"{"jsonrpc":"2.0","method":"notifications/progress","params":{}}"#);
    client.send(r#"{"jsonrpc":"2.0","id":40,"result":{}}"#);
    client
        .send(r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":77}}"#);
    let ping = client.ask("ping", "{}");
    assert_eq!(
        client.line(),
        format!(r#"{{"jsonrpc":"2.0","id":{ping},"result":{{}}}}"#)
    );
    assert_eq!(client.close().len(), 0);
}

#[test]
fn a_cancelled_call_ends_its_run_and_answers_nothing() {
    let games = games();
    let mut client = TestClient::open(Arc::clone(&games), ClientOpening::Stateless);
    games
        .launch(
            &fake_games::binary(),
            &FakeGame::HoldsARun.args(),
            &CallCancel::default(),
        )
        .unwrap();
    let run = client.ask_call("sim_run", r#"{"to":{"tick":9}}"#);
    // A second request of the id of one that runs fails.
    client.send(&format!(
        r#"{{"jsonrpc":"2.0","id":{run},"method":"tools/call","params":{{"_meta":{},"name":"sim_status"}}}}"#,
        TestClient::META
    ));
    let twice = client.reply();
    assert_eq!(twice.id, Some(RpcId::Number(run)));
    assert_eq!(
        error(&twice),
        (-32600, format!("a request of the id {run} runs").as_str())
    );
    client.send(&format!(
        r#"{{"jsonrpc":"2.0","method":"notifications/cancelled","params":{{"requestId":{run},"reason":"t"}}}}"#
    ));
    // The cancel reaches the game, whose status counts one cancel of the run it holds, once the
    // run's thread sent it: whether a status's call or the run reached it first, the run's thread
    // sends the cancel after the run.
    let client = RefCell::new(client);
    Spin::until("the cancel reaches the game", || {
        let (status, failed) = client.borrow_mut().call("sim_status", "{}");
        assert!(!failed, "{status}");
        status == "after tick 1, lobby\nscript failures: 0"
    });
    // The run answers nothing, to the server's end.
    let rest = client.into_inner().close();
    assert!(rest.is_empty(), "{rest:?}");
}
