//! The tests' client of the server: requests on a pipe into a server on a thread of its own, its
//! replies read from another.

use std::io::{self, PipeReader, PipeWriter, Write as _};
use std::sync::Arc;

use campfire_codec::{Json, JsonValue};
use campfire_threads::{ThreadName, Worker};
use serde::Deserialize;

use crate::game_tools::GameTools;
use crate::games::Games;
use crate::line_reader::LineReader;
use crate::mcp_server::McpServer;
use crate::rpc_id::RpcId;

/// How a test's client opens: by the `initialize` handshake of 2025-11-25, or by the discovery of
/// 2026-07-28, whose requests each name it in their `_meta`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ClientOpening {
    Handshake,
    Stateless,
}

/// A client of a server on a thread of its own. Its drop closes the server's input, as Claude
/// Code stops it, then waits for the server's end.
#[derive(Debug)]
pub(crate) struct TestClient {
    /// Dropped first, which ends the server.
    requests: Option<PipeWriter>,
    replies: LineReader<PipeReader>,
    opening: ClientOpening,
    next: i64,
    _server: Worker,
}

/// A reply as the tests read it.
#[derive(Debug, Deserialize)]
pub(crate) struct TestReply {
    pub(crate) id: Option<RpcId>,
    pub(crate) result: Option<JsonValue>,
    pub(crate) error: Option<TestError>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct TestError {
    pub(crate) code: i32,
    pub(crate) message: String,
    pub(crate) data: Option<JsonValue>,
}

/// A call's result as the tests read it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TestCallResult {
    content: Vec<TestContent>,
    is_error: bool,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum TestContent {
    Text { text: String },
}

impl TestClient {
    /// The `_meta` of a request of 2026-07-28.
    pub(crate) const META: &str = r#"{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}"#;

    /// A client of a server of `games`, not yet opened.
    pub(crate) fn unopened(games: Arc<Games>, opening: ClientOpening) -> Self {
        let (input, requests) = io::pipe().unwrap();
        let (replies, output) = io::pipe().unwrap();
        let server = McpServer::new(GameTools::new(games), Box::new(output));
        let server = Worker::start(ThreadName::fixture("mcp-server"), move || {
            let mut input = input;
            server.serve(&mut input).unwrap();
        });
        Self {
            requests: Some(requests),
            replies: LineReader::new(replies, 1 << 24),
            opening,
            next: 1,
            _server: server,
        }
    }

    /// A client of a server of `games`, opened by `opening`.
    pub(crate) fn open(games: Arc<Games>, opening: ClientOpening) -> Self {
        let mut client = Self::unopened(games, opening);
        match opening {
            ClientOpening::Handshake => {
                let opened = client.request(
                    "initialize",
                    r#"{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"t","version":"1"}}"#,
                );
                assert!(opened.result.is_some(), "{opened:?}");
                client.send(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
            }
            ClientOpening::Stateless => {
                let discovered = client.request("server/discover", "{}");
                assert!(discovered.result.is_some(), "{discovered:?}");
            }
        }
        client
    }

    /// Sends the line `message`.
    pub(crate) fn send(&mut self, message: &str) {
        self.send_bytes(message.as_bytes());
    }

    /// Sends the line of `bytes`, which may be no UTF-8.
    pub(crate) fn send_bytes(&mut self, bytes: &[u8]) {
        let requests = self.requests.as_mut().unwrap();
        requests.write_all(bytes).unwrap();
        requests.write_all(b"\n").unwrap();
    }

    /// The next reply's line, as the server wrote it.
    pub(crate) fn line(&mut self) -> String {
        let line = self.replies.next().unwrap().expect("a reply");
        String::from_utf8(line.to_vec()).unwrap()
    }

    /// The next reply.
    pub(crate) fn reply(&mut self) -> TestReply {
        Json::parse(&self.line()).unwrap()
    }

    /// Sends the request `method` of `params`, its `_meta` added under the stateless opening,
    /// without its reply; gives its id.
    pub(crate) fn ask(&mut self, method: &str, params: &str) -> i64 {
        let params = match (self.opening, params) {
            (ClientOpening::Handshake, params) => params.to_owned(),
            (ClientOpening::Stateless, "{}") => format!(r#"{{"_meta":{}}}"#, Self::META),
            (ClientOpening::Stateless, params) => {
                format!(r#"{{"_meta":{},{}"#, Self::META, &params[1..])
            }
        };
        let id = self.next;
        self.next += 1;
        self.send(&format!(
            r#"{{"jsonrpc":"2.0","id":{id},"method":"{method}","params":{params}}}"#
        ));
        id
    }

    /// The reply of the request `method` of `params`.
    pub(crate) fn request(&mut self, method: &str, params: &str) -> TestReply {
        let id = self.ask(method, params);
        let reply = self.reply();
        assert_eq!(reply.id, Some(RpcId::Number(id)), "{reply:?}");
        reply
    }

    /// Sends the call of the tool `name` of `arguments`, without its reply; gives its id.
    pub(crate) fn ask_call(&mut self, name: &str, arguments: &str) -> i64 {
        self.ask(
            "tools/call",
            &format!(r#"{{"name":"{name}","arguments":{arguments}}}"#),
        )
    }

    /// The text of `reply`, a call's, and whether it failed.
    pub(crate) fn call_text(reply: &TestReply) -> (String, bool) {
        let result: TestCallResult = reply.result.as_ref().expect("a result").read().unwrap();
        let [TestContent::Text { text }] = <[TestContent; 1]>::try_from(result.content).unwrap();
        (text, result.is_error)
    }

    /// The text of the call of the tool `name` of `arguments`, and whether it failed.
    pub(crate) fn call(&mut self, name: &str, arguments: &str) -> (String, bool) {
        let id = self.ask_call(name, arguments);
        let reply = self.reply();
        assert_eq!(reply.id, Some(RpcId::Number(id)), "{reply:?}");
        Self::call_text(&reply)
    }

    /// Closes the server's input, and gives the replies it wrote before its end.
    pub(crate) fn close(mut self) -> Vec<TestReply> {
        self.requests = None;
        let mut replies = Vec::new();
        while let Some(line) = self.replies.next().unwrap() {
            replies.push(Json::parse(str::from_utf8(line).unwrap()).unwrap());
        }
        replies
    }
}
