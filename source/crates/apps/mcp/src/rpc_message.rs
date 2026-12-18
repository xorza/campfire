use campfire_codec::{Json, JsonValue};
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::rpc_failure::RpcFailure;
use crate::rpc_id::RpcId;

/// A message the client sent, as JSON-RPC 2.0 reads it: a request with a method and an id, a
/// notification with a method alone, or with neither a response to a request, which this server
/// never sends.
#[derive(Debug, Deserialize)]
pub(crate) struct RpcMessage {
    #[expect(dead_code, reason = "read to refuse a message of another version")]
    jsonrpc: JsonRpc,
    pub(crate) id: Option<RpcId>,
    pub(crate) method: Option<String>,
    params: Option<JsonValue>,
}

/// The one version of JSON-RPC.
#[derive(Debug, Deserialize)]
enum JsonRpc {
    #[serde(rename = "2.0")]
    V2,
}

/// A message's id alone, of a message that reads as no request, so its error names it.
#[derive(Debug, Deserialize)]
pub(crate) struct IdOnly {
    pub(crate) id: Option<RpcId>,
}

/// The `_meta` of a request, where 2026-07-28 names its revision and the client's capabilities.
#[derive(Debug, Default, Deserialize)]
pub(crate) struct RequestMeta {
    #[serde(rename = "io.modelcontextprotocol/protocolVersion")]
    pub(crate) protocol_version: Option<String>,
    #[serde(rename = "io.modelcontextprotocol/clientCapabilities")]
    pub(crate) client_capabilities: Option<JsonValue>,
}

/// A request's params, by their `_meta` alone.
#[derive(Debug, Deserialize)]
struct MetaParams {
    #[serde(rename = "_meta", default)]
    meta: RequestMeta,
}

/// `initialize`'s params, by the revision the client asks for.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct InitializeParams {
    pub(crate) protocol_version: String,
}

/// `tools/call`'s params.
#[derive(Debug, Deserialize)]
pub(crate) struct ToolCallParams {
    pub(crate) name: String,
    pub(crate) arguments: Option<JsonValue>,
}

/// `notifications/cancelled`'s params.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CancelledParams {
    pub(crate) request_id: RpcId,
}

impl RpcMessage {
    /// The message's params as a `P`, none read as an empty object.
    pub(crate) fn params<P: DeserializeOwned>(&self) -> Result<P, RpcFailure> {
        let params = match &self.params {
            Some(params) => params.read(),
            None => Json::parse("{}"),
        };
        params.map_err(RpcFailure::Params)
    }

    /// The `_meta` of the message's params.
    pub(crate) fn meta(&self) -> Result<RequestMeta, RpcFailure> {
        Ok(self.params::<MetaParams>()?.meta)
    }
}
