//! Campfire's MCP server: Claude Code starts it from the repository's `.mcp.json`, and it serves
//! the tools that start the workspace's games, each with its console, and read and drive their
//! matches, over MCP's stdio (02-engine-core.md, One MCP server starts the games;
//! 02-engine-core.md, Our own MCP server). It finds the workspace by its own binary, built in the target directory's
//! `release-dev`. Its log goes to standard error, filtered by `RUST_LOG` (`info` by default).

use std::env;
use std::io;
use std::process::ExitCode;
use std::sync::Arc;

use campfire_common::{ErrorReport, ExitStatus};
use campfire_logging::Logging;
use tracing::error;

use crate::game_limits::GameLimits;
use crate::game_tools::GameTools;
use crate::games::Games;
use crate::mcp_server::McpServer;

mod build_event;
mod call_cancel;
mod call_result;
mod child_input;
mod error;
mod event_ring;
mod game_client;
mod game_command;
mod game_end;
mod game_event;
mod game_handle;
mod game_kind;
mod game_limits;
mod game_process;
mod game_tools;
mod games;
mod line_reader;
mod line_tail;
mod mcp_server;
mod message_writer;
mod process_exit;
mod revision;
mod rpc_failure;
mod rpc_id;
mod rpc_message;
mod rpc_method;
mod tool;
mod tool_name;
mod tool_params;

fn main() -> ExitCode {
    let _log = Logging {
        terminal: "info",
        file: "info",
    }
    .start();
    let own = env::current_exe().ok();
    // The binary lies in `<target>/<profile>/`.
    let Some(target) = own
        .as_ref()
        .and_then(|own| own.parent()?.parent())
        .map(ToOwned::to_owned)
    else {
        error!("the server's binary lies in no target directory");
        return ExitCode::from(ExitStatus::Failure);
    };
    let games = Arc::new(Games::new(target, own, GameLimits::DEFAULT));
    let server = McpServer::new(GameTools::new(games), Box::new(io::stdout()));
    match server.serve(&mut io::stdin().lock()) {
        Ok(()) => ExitCode::from(ExitStatus::Success),
        Err(failure) => {
            error!(error = %ErrorReport::of(&failure), "the server's input does not read");
            ExitCode::from(ExitStatus::Failure)
        }
    }
}

#[cfg(test)]
mod fake_games;
#[cfg(test)]
mod test_client;
