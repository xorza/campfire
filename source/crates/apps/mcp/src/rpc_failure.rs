use campfire_codec::JsonError;
use campfire_common::ErrorReport;
use serde::Serialize;
use thiserror::Error;

use crate::revision::Revision;
use crate::rpc_id::RpcId;

/// Why a message fails as JSON-RPC, a JSON-RPC error's case: a request MCP's schema refuses, as
/// MCP leaves a call's own failure to its result (02-engine-core.md, A failed call is the tool's
/// result).
#[derive(Debug, Error)]
pub(crate) enum RpcFailure {
    #[error("the line is no UTF-8")]
    NoText,
    #[error("the line is no JSON")]
    Parse(#[source] JsonError),
    #[error("the message is no JSON-RPC 2.0 request")]
    Invalid(#[source] JsonError),
    #[error("no method {0}")]
    NoMethod(String),
    #[error("the params do not read")]
    Params(#[source] JsonError),
    #[error(
        "the request names no revision of MCP: open with initialize, or name it in _meta's \
         io.modelcontextprotocol/protocolVersion"
    )]
    NoRevision,
    #[error("the request's _meta names no io.modelcontextprotocol/clientCapabilities")]
    NoCapabilities,
    #[error("unsupported protocol version {requested}")]
    Unsupported { requested: String },
    #[error("no tool {name}; the nearest are {nearest:?}")]
    NoTool { name: String, nearest: Vec<String> },
    #[error("a request of the id {0} runs")]
    Running(RpcId),
}

/// A JSON-RPC error as it is written.
#[derive(Debug, Serialize)]
pub(crate) struct RpcError<'a> {
    code: i32,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<UnsupportedData<'a>>,
}

/// The data of an error of a revision this server does not speak: the revisions it speaks.
#[derive(Debug, Serialize)]
struct UnsupportedData<'a> {
    supported: &'static [Revision],
    requested: &'a str,
}

impl RpcFailure {
    /// The error as it is written: its code, JSON-RPC's or MCP's, and its message with its causes.
    pub(crate) fn error(&self) -> RpcError<'_> {
        let code = match self {
            Self::NoText | Self::Parse(_) => -32700,
            Self::Invalid(_) | Self::Running(_) => -32600,
            Self::NoMethod(_) => -32601,
            Self::Params(_) | Self::NoRevision | Self::NoCapabilities | Self::NoTool { .. } => {
                -32602
            }
            Self::Unsupported { .. } => -32022,
        };
        let data = match self {
            Self::Unsupported { requested } => Some(UnsupportedData {
                supported: &Revision::ALL,
                requested,
            }),
            _ => None,
        };
        RpcError {
            code,
            message: ErrorReport::of(self).to_string(),
            data,
        }
    }
}
