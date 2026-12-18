/// Who gave a command: a player, by its input, or the mode's scripts, as its units' owner's
/// (04-capabilities/control.md, A mode's order sees what the server holds).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandSource {
    Player,
    Mode,
}
