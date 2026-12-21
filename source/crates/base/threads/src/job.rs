use campfire_common::NamedEnum;

/// A job that holds an OS thread of its own: every thread the engine starts, each under its name,
/// which a profiler and a panic show (02-engine-core.md, Every thread is a job of one list).
#[derive(Debug, Clone, Copy, PartialEq, Eq, NamedEnum)]
pub enum Job {
    /// Writes the process's log file.
    Log,
    /// Writes the process's log to its standard error.
    Terminal,
    /// Appends and syncs a session's journal.
    Journal,
    /// Applies, encodes, hashes and writes a session's checkpoint.
    Checkpoints,
    /// Writes a session's published log as its server exits.
    Publish,
    /// Writes a local server's reports' logs.
    Reports,
    /// Writes a client's latest receipt.
    Receipts,
    /// Runs a singleplayer client's local server.
    #[name = "local-server"]
    LocalServer,
    /// Runs the server a client hosts, which players join over the network.
    #[name = "hosted-server"]
    HostedServer,
    /// Waits on a server's UDP endpoint's socket and runs its packet sessions' timers, apart from
    /// a client's in a process that runs both.
    #[name = "server-endpoint"]
    ServerEndpoint,
    /// Waits on a client's UDP endpoint's socket and runs its packet session's timers.
    #[name = "client-endpoint"]
    ClientEndpoint,
    /// Maps a server's port at its router.
    #[name = "port-map"]
    PortMap,
    /// Converts and hashes an import's files on one core of each.
    Import,
    /// Reads the lines of a game's console from its standard input.
    Console,
    /// Writes a game's console to its standard output.
    #[name = "console-out"]
    ConsoleOut,
    /// Plays a check's matches on one core of each.
    #[name = "check-play"]
    CheckPlay,
    /// Publishes a server's listing to its relays.
    #[name = "relay-writer"]
    RelayWriter,
    /// Reads the events of a subscription from one relay.
    #[name = "relay-reader"]
    RelayReader,
    /// Runs one tool call of the MCP server.
    #[name = "mcp-call"]
    McpCall,
    /// Runs a game the MCP server started: its process, the calls it holds and its log.
    #[name = "mcp-game"]
    McpGame,
    /// Reads or writes a pipe of a process the MCP server started.
    #[name = "child-pipe"]
    ChildPipe,
}

impl Job {
    /// The most bytes of a thread's name Linux keeps, `TASK_COMM_LEN` less its NUL.
    pub const MAX_NAME: usize = 15;
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    /// Each job's name is whole in a profiler, at most 15 bytes, and no two jobs share one.
    #[test]
    fn each_job_has_its_own_name_whole() {
        let names: Vec<&str> = Job::ALL.iter().map(|job| job.name()).collect();
        assert_eq!(names.len(), 21);
        let long: Vec<&str> = (names.iter().copied())
            .filter(|name| name.len() > Job::MAX_NAME)
            .collect();
        assert_eq!(long, Vec::<&str>::new());
        assert_eq!(names.iter().collect::<BTreeSet<_>>().len(), names.len());
    }
}
