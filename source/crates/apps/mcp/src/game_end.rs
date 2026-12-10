use crate::error::GameFailure;
use crate::process_exit::ProcessExit;

/// How a game ended: its exit status, and the last errors of its log, or with none the last
/// lines of its standard error (02-engine-core.md, A game's standard error is piped and copied).
#[derive(Debug, Clone)]
pub(crate) struct GameEnd {
    pub(crate) status: ProcessExit,
    pub(crate) errors: String,
}

impl From<GameEnd> for GameFailure {
    fn from(end: GameEnd) -> Self {
        Self::Exited {
            status: end.status,
            errors: end.errors,
        }
    }
}
