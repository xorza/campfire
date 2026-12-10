//! The result a log ends with.

use crate::session_log::error::ResultError;
use crate::session_log::file::LoggedResult;
use crate::session_log::journal::Journal;
use crate::session_log::wire::len;
use crate::session_log::{SessionLog, journal_records};
use crate::session_result::SessionResult;
use crate::signature::Signature;
use crate::signed::InSession;
use crate::signer::Signer;

impl SessionLog {
    /// Ends the session with `result`, with the server key's `signature` over it, which must
    /// stop before the next tick. A refused result leaves the log unchanged.
    pub(crate) fn record_result(
        &mut self,
        result: SessionResult,
        signature: &Signature,
        journal: Option<&mut Journal>,
    ) -> Result<(), ResultError> {
        let server_key = &self.header.terms.server_key;
        let id = self.session_id;
        let signed = InSession {
            session_id: id,
            record: &result,
        };
        let server_key = *server_key;
        if !self.checks.verifies(signature, &server_key, &signed) {
            return Err(ResultError::BadSignature);
        }
        self.take_result(result, signature, journal)
    }

    /// Ends the session with `result` as `record_result` does, signed here by `server`, of the
    /// terms' server key, whose signature over the result the log made needs no check.
    pub fn serve_result(
        &mut self,
        result: SessionResult,
        server: &Signer,
        journal: Option<&mut Journal>,
    ) -> Result<(), ResultError> {
        self.debug_server(server);
        let signature = server.sign_with(
            &InSession {
                session_id: self.session_id,
                record: &result,
            },
            &mut self.message,
        );
        self.take_result(result, &signature, journal)
    }

    /// Ends the session with `result`, whose `signature` is the server's.
    fn take_result(
        &mut self,
        result: SessionResult,
        signature: &Signature,
        journal: Option<&mut Journal>,
    ) -> Result<(), ResultError> {
        assert!(self.result.is_none(), "a session ends once");
        if result.tick != self.next_tick() {
            return Err(ResultError::Tick);
        }
        let logged = LoggedResult {
            result,
            signature: *signature,
        };
        self.record.clear();
        journal_records::write_result(&mut self.record, &logged);
        self.room.took_result(len(self.record.len()));
        self.journal_record(journal);
        self.result = Some(logged);
        Ok(())
    }
}
