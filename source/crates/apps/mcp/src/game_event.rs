use campfire_console::Output;

use crate::game_command::GameCommand;
use crate::line_reader::LineError;

/// What a game's thread hears: its callers' commands, and what its pipes' threads read.
#[derive(Debug)]
pub(crate) enum GameEvent {
    Command(GameCommand),
    /// A line of the game's console.
    Heard(Output),
    /// A line of the game's standard error, which its end may name.
    ErrorLine(String),
    /// One of the game's output pipes ended.
    PipeEnded,
    /// One of the game's output pipes gives no more lines.
    PipeFailed(LineError),
    /// The game's last client is gone.
    Released,
}
