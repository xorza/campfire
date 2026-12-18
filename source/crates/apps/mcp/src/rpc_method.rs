use campfire_common::NamedEnum;

/// A method of MCP this server takes: a request, or a notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, NamedEnum)]
pub(crate) enum RpcMethod {
    /// Opens a session of a revision before 2026-07-28.
    #[name = "initialize"]
    Initialize,
    /// Gives the revisions and capabilities of the server, in 2026-07-28's stead of `initialize`.
    #[name = "server/discover"]
    Discover,
    #[name = "ping"]
    Ping,
    #[name = "tools/list"]
    ToolsList,
    #[name = "tools/call"]
    ToolsCall,
    /// The client's end of the handshake: a notification.
    #[name = "notifications/initialized"]
    Initialized,
    /// A cancel of a request the client sent: a notification.
    #[name = "notifications/cancelled"]
    Cancelled,
}
