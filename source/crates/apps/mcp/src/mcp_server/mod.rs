use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::sync::Arc;

use campfire_codec::{Json, JsonValue};
use campfire_common::NamedEnum;
use campfire_console::NearestNames;
use campfire_threads::{Job, Worker};
use serde::Serialize;

use crate::call_cancel::CallCancel;
use crate::call_result::CallResult;
use crate::error::GameFailure;
use crate::game_tools::GameTools;
use crate::line_reader::{LineError, LineReader};
use crate::message_writer::MessageWriter;
use crate::revision::Revision;
use crate::rpc_failure::RpcFailure;
use crate::rpc_id::RpcId;
use crate::rpc_message::{
    CancelledParams, IdOnly, InitializeParams, RequestMeta, RpcMessage, ToolCallParams,
};
use crate::rpc_method::RpcMethod;
use crate::tool::Tool;
use crate::tool_name::ToolName;

/// The MCP server: JSON-RPC 2.0 on newline-delimited lines of its input and output, MCP's stdio,
/// serving the tools of the games (02-engine-core.md, Our own MCP server). It reads its input on
/// its own thread and answers each request there but a tool's call, which runs on a thread of
/// its own, so a long call delays neither the others nor its cancel.
#[derive(Debug)]
pub(crate) struct McpServer {
    tools: GameTools,
    /// The tools, as `tools/list` gives them, made once.
    listed: Vec<Tool>,
    writer: Arc<MessageWriter>,
    /// The calls that run, `CALLS` at most, each by its request's id.
    calls: BTreeMap<RpcId, RunningCall>,
    /// The revision the `initialize` handshake opened, which a request of no `_meta` speaks.
    opened: Option<Revision>,
}

/// A tool's call that runs: its cancel, and its thread, joined once it answered.
#[derive(Debug)]
struct RunningCall {
    cancel: Arc<CallCancel>,
    _thread: Worker,
}

/// A result as a revision has it: 2026-07-28 names its type, and a result a client may keep its
/// caching hints; an earlier revision has neither.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Shaped<'a, R> {
    #[serde(flatten)]
    body: &'a R,
    #[serde(skip_serializing_if = "Option::is_none")]
    result_type: Option<ResultType>,
    #[serde(skip_serializing_if = "Option::is_none", flatten)]
    cache: Option<CacheHints>,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum ResultType {
    Complete,
}

/// How long a client may keep a result, and with whom it shares it: never, and with none, as a
/// rebuilt server may list other tools.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
struct CacheHints {
    ttl_ms: u64,
    cache_scope: CacheScope,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum CacheScope {
    Private,
}

/// `initialize`'s result.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Opened {
    protocol_version: Revision,
    capabilities: Capabilities,
    server_info: ServerInfo,
    instructions: &'static str,
}

/// `server/discover`'s result.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Discovered {
    supported_versions: &'static [Revision],
    capabilities: Capabilities,
    instructions: &'static str,
    #[serde(rename = "_meta")]
    meta: DiscoveredMeta,
}

#[derive(Debug, Serialize)]
struct DiscoveredMeta {
    #[serde(rename = "io.modelcontextprotocol/serverInfo")]
    server_info: ServerInfo,
}

/// The capabilities of the server: tools, whose list never changes as it runs.
#[derive(Debug, Serialize)]
struct Capabilities {
    tools: ToolsCapability,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ToolsCapability {
    list_changed: bool,
}

#[derive(Debug, Serialize)]
struct ServerInfo {
    name: &'static str,
    version: &'static str,
}

/// `tools/list`'s result: every tool, in one page.
#[derive(Debug, Serialize)]
struct Listed<'a> {
    tools: &'a [Tool],
}

/// `ping`'s result: an empty object, as a result's shape writes a unit.
#[derive(Debug, Serialize)]
struct Pong;

impl McpServer {
    /// The most bytes of a message of the client: a tool's call is a few hundred.
    const LINE_LEN: usize = 1 << 20;

    /// The most calls that run at once: as many as the games, four times over.
    const CALLS: usize = 64;

    /// The server's instructions, which Claude Code loads as a session starts (02-engine-core.md,
    /// The instructions say the loop).
    pub(crate) const INSTRUCTIONS: &str = "Campfire's games, run and read by an agent. The loop: \
start a game with game_start, a local match of the client (`local --data <dir> <mode dir>`), \
which starts paused after its first tick; run it with sim_run to a tick, a count of ticks or \
until a unit's state, an event, a script failure or the match's end, which pauses it there; read \
it with sim_status and sim_units, whose replies name the tick they read, game_events for its log \
and game_vitals for its process's and frames' health; then stop it with game_stop. A game is \
named by the handle game_start gives, or by none when it is the only one. A failed call says \
what to change.";

    const SERVER_INFO: ServerInfo = ServerInfo {
        name: "campfire",
        version: env!("CARGO_PKG_VERSION"),
    };

    const CAPABILITIES: Capabilities = Capabilities {
        tools: ToolsCapability {
            list_changed: false,
        },
    };

    /// A server of `tools`, which writes its messages to `out`.
    pub(crate) fn new(tools: GameTools, out: Box<dyn Write + Send>) -> Self {
        Self {
            tools,
            listed: Tool::all(),
            writer: Arc::new(MessageWriter::new(out)),
            calls: BTreeMap::new(),
            opened: None,
        }
    }

    /// Serves the messages of `input` to its end, then cancels the calls that run and stops the
    /// games, as MCP's stdio names the end of a server's input its stop (02-engine-core.md, A
    /// game stops as its console's input ends); a line past its bound, or an input that does not
    /// read, ends it as its end does.
    pub(crate) fn serve(mut self, input: &mut dyn Read) -> Result<(), LineError> {
        let mut lines = LineReader::new(input, Self::LINE_LEN);
        let served = loop {
            match lines.next() {
                Ok(Some(line)) => self.take(line),
                Ok(None) => break Ok(()),
                Err(error) => break Err(error),
            }
        };
        self.close();
        served
    }

    /// Takes a line of the input.
    fn take(&mut self, line: &[u8]) {
        self.calls.retain(|_, call| !call.cancel.done());
        let Ok(text) = str::from_utf8(line) else {
            return self.writer.error(None, &RpcFailure::NoText);
        };
        let value = match Json::parse::<JsonValue>(text) {
            Ok(value) => value,
            Err(error) => return self.writer.error(None, &RpcFailure::Parse(error)),
        };
        let message = match value.read::<RpcMessage>() {
            Ok(message) => message,
            Err(error) => {
                let id = value.read::<IdOnly>().ok().and_then(|only| only.id);
                return self.writer.error(id.as_ref(), &RpcFailure::Invalid(error));
            }
        };
        match (&message.method, message.id.clone()) {
            (Some(method), Some(id)) => {
                if let Err(failure) = self.request(&id, method, &message) {
                    self.writer.error(Some(&id), &failure);
                }
            }
            (Some(method), None) => self.notification(method, &message),
            // A response, to no request this server sent.
            (None, _) => {}
        }
    }

    /// Answers the request `id`, or fails it as JSON-RPC.
    fn request(
        &mut self,
        id: &RpcId,
        method: &str,
        message: &RpcMessage,
    ) -> Result<(), RpcFailure> {
        let Some(method) = RpcMethod::named(method) else {
            return Err(RpcFailure::NoMethod(method.to_owned()));
        };
        match method {
            RpcMethod::Initialize => {
                let params: InitializeParams = message.params()?;
                let asked = Revision::named(&params.protocol_version);
                let revision = asked
                    .filter(|revision| !revision.stateless())
                    .unwrap_or(Revision::LATEST_HANDSHAKE);
                self.opened = Some(revision);
                let opened = Opened {
                    protocol_version: revision,
                    capabilities: Self::CAPABILITIES,
                    server_info: Self::SERVER_INFO,
                    instructions: Self::INSTRUCTIONS,
                };
                self.writer.result(id, &opened);
            }
            RpcMethod::Discover => {
                let revision = Self::named_revision(&message.meta()?)?;
                let discovered = Discovered {
                    supported_versions: &Revision::ALL,
                    capabilities: Self::CAPABILITIES,
                    instructions: Self::INSTRUCTIONS,
                    meta: DiscoveredMeta {
                        server_info: Self::SERVER_INFO,
                    },
                };
                self.writer
                    .result(id, &Shaped::cached(&discovered, revision));
            }
            RpcMethod::Ping => {
                let revision = self.revision(message)?;
                self.writer.result(id, &Shaped::of(&Pong, revision));
            }
            RpcMethod::ToolsList => {
                let revision = self.revision(message)?;
                let listed = Listed {
                    tools: &self.listed,
                };
                self.writer.result(id, &Shaped::cached(&listed, revision));
            }
            RpcMethod::ToolsCall => {
                let revision = self.revision(message)?;
                let params: ToolCallParams = message.params()?;
                self.call(id, revision, params)?;
            }
            RpcMethod::Initialized | RpcMethod::Cancelled => {
                return Err(RpcFailure::NoMethod(method.name().to_owned()));
            }
        }
        Ok(())
    }

    /// Takes a notification: a cancel ends the call it names, and any other is read past.
    fn notification(&self, method: &str, message: &RpcMessage) {
        if RpcMethod::named(method) != Some(RpcMethod::Cancelled) {
            return;
        }
        // A cancel of no call that runs came after its answer, as MCP allows.
        let Ok(params) = message.params::<CancelledParams>() else {
            return;
        };
        if let Some(call) = self.calls.get(&params.request_id) {
            call.cancel.fire();
        }
    }

    /// The revision a request speaks: the one its `_meta` names, or the one `initialize` opened.
    fn revision(&self, message: &RpcMessage) -> Result<Revision, RpcFailure> {
        let meta = message.meta()?;
        if meta.protocol_version.is_some() {
            return Self::named_revision(&meta);
        }
        self.opened.ok_or(RpcFailure::NoRevision)
    }

    /// The revision `meta` names, with the client's capabilities that 2026-07-28 asks of it.
    fn named_revision(meta: &RequestMeta) -> Result<Revision, RpcFailure> {
        let Some(named) = &meta.protocol_version else {
            return Err(RpcFailure::NoRevision);
        };
        let revision = Revision::named(named).ok_or_else(|| RpcFailure::Unsupported {
            requested: named.clone(),
        })?;
        if revision.stateless() && meta.client_capabilities.is_none() {
            return Err(RpcFailure::NoCapabilities);
        }
        Ok(revision)
    }

    /// Starts the call `params` of the request `id` on a thread of its own, which answers it.
    fn call(
        &mut self,
        id: &RpcId,
        revision: Revision,
        params: ToolCallParams,
    ) -> Result<(), RpcFailure> {
        let Some(name) = ToolName::named(&params.name) else {
            let names = ToolName::ALL.iter().copied().map(ToolName::name);
            let nearest = NearestNames::of(&params.name, names);
            return Err(RpcFailure::NoTool {
                nearest: nearest.iter().map(ToOwned::to_owned).collect(),
                name: params.name,
            });
        };
        if self.calls.contains_key(id) {
            return Err(RpcFailure::Running(id.clone()));
        }
        if self.calls.len() >= Self::CALLS {
            let full = GameFailure::TooManyCalls {
                calls: self.calls.len(),
            };
            self.writer
                .result(id, &Shaped::of(&CallResult::failure(&full), revision));
            return Ok(());
        }
        let cancel = Arc::new(CallCancel::default());
        let thread = Worker::start(Job::McpCall, {
            let tools = self.tools.clone();
            let writer = Arc::clone(&self.writer);
            let cancel = Arc::clone(&cancel);
            let id = id.clone();
            move || {
                let result = tools.answer(name, params.arguments.as_ref(), &cancel);
                cancel.finish(|| writer.result(&id, &Shaped::of(&result, revision)));
            }
        });
        self.calls.insert(
            id.clone(),
            RunningCall {
                cancel,
                _thread: thread,
            },
        );
        Ok(())
    }

    /// Cancels every call that runs, stops the games, then waits for the calls' ends.
    fn close(&mut self) {
        for call in self.calls.values() {
            call.cancel.fire();
        }
        self.tools.close();
        self.calls.clear();
    }
}

impl<'a, R> Shaped<'a, R> {
    /// `body` as `revision` has a result.
    const fn of(body: &'a R, revision: Revision) -> Self {
        Self {
            body,
            result_type: if revision.stateless() {
                Some(ResultType::Complete)
            } else {
                None
            },
            cache: None,
        }
    }

    /// `body` as `revision` has a result a client may keep.
    const fn cached(body: &'a R, revision: Revision) -> Self {
        let mut shaped = Self::of(body, revision);
        if revision.stateless() {
            shaped.cache = Some(CacheHints {
                ttl_ms: 0,
                cache_scope: CacheScope::Private,
            });
        }
        shaped
    }
}

#[cfg(test)]
mod tests;
