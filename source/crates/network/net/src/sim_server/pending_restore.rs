use std::sync::Arc;

use campfire_host::RestoredSession;
use campfire_host::ServerBots;
use campfire_host::ServerSetup;
use campfire_package::ModePackages;
use campfire_runner::{CheckedTerms, SessionRules, TermsError};

/// A session to restore in an app's first frame, as a match starts in a fixed tick: the one a stop
/// ended, as its server starts again, or the one a load went back to. The server's session
/// restores it while it waits.
#[derive(Debug)]
pub struct PendingRestore {
    pub session: RestoredSession,
    pub packages: Arc<ModePackages>,
    pub server: ServerSetup,
    pub bots: ServerBots,
    /// The session's terms as the rules of `packages` checked them.
    pub(crate) checked: CheckedTerms,
}

/// A session to restore, its terms not yet checked by the rules of the packages the server
/// runs now.
#[derive(Debug)]
pub struct UncheckedRestore {
    pub session: RestoredSession,
    pub packages: Arc<ModePackages>,
    pub server: ServerSetup,
    pub bots: ServerBots,
}

impl PendingRestore {
    /// The restore of `unchecked`; an error when the rules of its packages do not admit the
    /// terms the session ran under, as packages changed since then may not.
    pub fn check(unchecked: UncheckedRestore) -> Result<Self, TermsError> {
        let UncheckedRestore {
            session,
            packages,
            server,
            bots,
        } = unchecked;
        let checked = SessionRules::of(&packages).check(session.terms())?;
        Ok(Self {
            session,
            packages,
            server,
            bots,
            checked,
        })
    }

    /// The session's terms as the rules of its packages checked them.
    pub const fn checked(&self) -> &CheckedTerms {
        &self.checked
    }
}
