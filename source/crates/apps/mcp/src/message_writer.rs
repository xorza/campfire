use std::fmt::{self, Debug, Formatter};
use std::io::Write;
use std::sync::Mutex;

use campfire_codec::Json;
use campfire_common::ErrorReport;
use serde::Serialize;
use tracing::warn;

use crate::rpc_failure::{RpcError, RpcFailure};
use crate::rpc_id::RpcId;

/// The server's output, a JSON-RPC message a line, written whole under one lock by the thread
/// that answers, as MCP's stdio frames a message by its line and holds nothing else on the output.
#[derive(Debug)]
pub(crate) struct MessageWriter {
    state: Mutex<WriterState>,
}

struct WriterState {
    out: Box<dyn Write + Send>,
    /// A message's line, written here before it goes out.
    line: String,
    /// A write failed: the client is gone, and nothing more is written.
    failed: bool,
}

/// A response of a result.
#[derive(Debug, Serialize)]
struct Response<'a, R> {
    jsonrpc: &'static str,
    id: &'a RpcId,
    result: &'a R,
}

/// A response of an error; of no id for a message whose id does not read.
#[derive(Debug, Serialize)]
struct ErrorResponse<'a> {
    jsonrpc: &'static str,
    id: Option<&'a RpcId>,
    error: RpcError<'a>,
}

/// As its state, not its output, which holds no `Debug`.
impl Debug for WriterState {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("WriterState")
            .field("line", &self.line)
            .field("failed", &self.failed)
            .finish_non_exhaustive()
    }
}

impl MessageWriter {
    const JSONRPC: &str = "2.0";

    pub(crate) fn new(out: Box<dyn Write + Send>) -> Self {
        Self {
            state: Mutex::new(WriterState {
                out,
                line: String::new(),
                failed: false,
            }),
        }
    }

    /// Writes the response of `id` of `result`.
    pub(crate) fn result(&self, id: &RpcId, result: &impl Serialize) {
        self.write(&Response {
            jsonrpc: Self::JSONRPC,
            id,
            result,
        });
    }

    /// Writes the error `failure` of the request `id`.
    pub(crate) fn error(&self, id: Option<&RpcId>, failure: &RpcFailure) {
        self.write(&ErrorResponse {
            jsonrpc: Self::JSONRPC,
            id,
            error: failure.error(),
        });
    }

    fn write(&self, message: &impl Serialize) {
        let mut state = self
            .state
            .lock()
            .expect("no code panics holding the server's output");
        if state.failed {
            return;
        }
        let WriterState { out, line, failed } = &mut *state;
        line.clear();
        Json::write_into(message, line).expect("a string takes text");
        line.push('\n');
        if let Err(error) = out.write_all(line.as_bytes()).and_then(|()| out.flush()) {
            warn!(error = %ErrorReport::of(&error), "the client reads no more messages");
            *failed = true;
        }
    }
}
