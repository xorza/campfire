use std::path::PathBuf;
use std::sync::Arc;

use campfire_common::Tick;
use campfire_host::{Pace, ServerSetup};
use campfire_package::ModePackages;
use campfire_protocol::{ServerSeeds, SessionLog};
use campfire_runner::CheckedTerms;

/// A published log to replay in an app's first frame, as a local server opens a player's report
/// (08-sessions.md, The client opens a report): the log, the file it was read from, its seeds,
/// which it reveals, the tick the replay runs through before the match's clock starts, the log's
/// mode, the server's setup, the log's terms as the mode's rules checked them, and the pace the
/// replay holds at its end. The server's session replays it while it waits.
#[derive(Debug)]
pub struct PendingReplay {
    pub log: SessionLog,
    pub source: PathBuf,
    pub seeds: ServerSeeds,
    pub through: Tick,
    pub packages: Arc<ModePackages>,
    pub server: ServerSetup,
    pub checked: CheckedTerms,
    pub pace: Arc<Pace>,
}
