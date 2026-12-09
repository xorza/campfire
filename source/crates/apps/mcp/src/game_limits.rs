use std::time::Duration;

/// The bounds of a server's games, each a failure its caller reads when a game reaches it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct GameLimits {
    /// The games that run at once.
    pub(crate) games: usize,
    /// How long a game has to write its opening line.
    pub(crate) opening_wait: Duration,
    /// How long a stop waits for a game whose input closed, before the OS ends it; and for the
    /// rest of a game's output once it exited, which a process it started may hold open.
    pub(crate) patience: Duration,
    /// The calls a game has not answered.
    pub(crate) pending: usize,
    /// The bytes of a line of a game's output or of its standard error: a screenshot's PNG in
    /// base64 is its longest.
    pub(crate) line_len: usize,
    /// The bytes of requests a game has not read.
    pub(crate) input_len: usize,
}

impl GameLimits {
    pub(crate) const DEFAULT: Self = Self {
        games: 16,
        opening_wait: Duration::from_secs(30),
        patience: Duration::from_secs(5),
        pending: 64,
        line_len: 16 << 20,
        input_len: 1 << 20,
    };
}
