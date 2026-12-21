use std::collections::{BTreeMap, BTreeSet};

use campfire_codec::JsonValue;
use campfire_common::{PlayerSlot, Tick};
use campfire_host::{
    BoundNear, InputLogged, InputsDiscarded, JournalSyncSlow, Listening, MatchStarted, OrdersSent,
    SessionWritten, VitalsSampled,
};
use campfire_log::{LogEvent, LogLevel};
use campfire_net_payload::UnlinkReason;
use campfire_protocol::{AppliedInput, ListingPhase};
use campfire_session::{LinkLossCause, LinkLost, ServerVitals};
use campfire_verifier::Verified;

use crate::error::CheckError;
use crate::failure::CheckFailure;
use crate::lan_match::SessionListings;
use crate::process::Process;
use crate::process_log::ProcessLog;
use crate::process_outcome::ProcessOutcome;
use crate::session_kind::SessionKind;

/// What the check found wrong with a LAN match, from the processes' outcomes and logs; nothing
/// when the match passed.
#[derive(Debug, Default)]
pub(crate) struct Verdict {
    failures: Vec<CheckFailure>,
    samples: Vec<LastSample>,
}

/// The last sample of its vitals a process logged, which the check prints on a failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LastSample {
    pub(crate) process: Process,
    pub(crate) fields: JsonValue,
}

/// What a bot process logged of its match, the bot's index, the number of orders its script
/// holds, and whether it ran to its end: one the check stopped sent only some. Of the orders it
/// sent, those it kept are the ones no resume discarded.
#[derive(Debug)]
pub(crate) struct BotEvents {
    pub(crate) bot: usize,
    pub(crate) started: Option<MatchStarted>,
    pub(crate) sent: Vec<OrdersSent>,
    pub(crate) kept: Vec<OrdersSent>,
    pub(crate) scripted: usize,
    pub(crate) whole: bool,
}

impl BotEvents {
    /// What bot `bot`'s process logged in `log`, its script of `scripted` orders, and whether it
    /// ran to its end.
    pub(crate) fn of(
        bot: usize,
        log: &ProcessLog,
        scripted: usize,
        whole: bool,
    ) -> Result<Self, CheckError> {
        Ok(Self {
            bot,
            started: log.first::<MatchStarted>()?,
            sent: log.read_all::<OrdersSent>()?,
            kept: log.kept_orders()?,
            scripted,
            whole,
        })
    }
}

impl Verdict {
    /// Checks that `process` succeeded, and logged no warning, error or bound near its end.
    pub(crate) fn process(&mut self, process: Process, outcome: ProcessOutcome, log: &ProcessLog) {
        if outcome != ProcessOutcome::Succeeded {
            self.failures.push(CheckFailure::Ended { process, outcome });
        }
        self.read_lines(process, log);
    }

    /// Checks that `process` logged no warning or error but the inputs a resume discarded, which
    /// the orders' check counts, and a slow sync of a journal, its disk's (11-net-stack/testing.md,
    /// The LAN check takes a slow disk), and no bound near its end (11-net-stack/testing.md, The
    /// LAN check judges by vitals), and keeps its last sample of its vitals.
    fn read_lines(&mut self, process: Process, log: &ProcessLog) {
        let mut last = None;
        for line in log.lines() {
            let taken = matches!(line.read::<InputsDiscarded>(), Ok(Some(_)))
                || matches!(line.read::<JournalSyncSlow>(), Ok(Some(_)));
            if line.level >= LogLevel::Warn && !taken {
                self.failures.push(CheckFailure::Warned {
                    process,
                    level: line.level,
                    target: line.target.clone(),
                    fields: line.fields.clone(),
                });
            }
            if line.fields.text("message") == Some(BoundNear::MESSAGE) {
                self.failures.push(CheckFailure::NearBound {
                    process,
                    fields: line.fields.clone(),
                });
            }
            if line.target == VitalsSampled::<ServerVitals>::TARGET {
                last = Some(&line.fields);
            }
        }
        if let Some(fields) = last {
            self.samples.push(LastSample {
                process,
                fields: fields.clone(),
            });
        }
    }

    /// Checks that the host of `session` counted in its vitals, `sampled`, each input it logged
    /// late in `logged`, the last period's sample of its exit among them.
    pub(crate) fn late_inputs(
        &mut self,
        session: SessionKind,
        logged: &[InputLogged],
        sampled: &[VitalsSampled<ServerVitals>],
    ) {
        if sampled.is_empty() {
            self.failures.push(CheckFailure::NoVitals { session });
            return;
        }
        let late = logged
            .iter()
            .filter(|input| input.tick > input.stamp)
            .count();
        let late = u64::try_from(late).expect("a count fits");
        let counted = (sampled.iter())
            .filter_map(|sampled| sampled.sample.inputs.late_ticks)
            .map(|late| late.count.get())
            .sum();
        if late != counted {
            self.failures.push(CheckFailure::LateInputs {
                session,
                logged: late,
                counted,
            });
        }
    }

    /// Checks that `process`, which the check stops mid-match, ran until it did, and logged no
    /// warning or error.
    pub(crate) fn stopped(&mut self, process: Process, outcome: ProcessOutcome, log: &ProcessLog) {
        if outcome != ProcessOutcome::Stopped {
            self.failures
                .push(CheckFailure::NotStopped { process, outcome });
        }
        self.read_lines(process, log);
    }

    /// Checks that the impostor bot exited with failure, and logged why its link failed: the
    /// server's key, which its pin does not take (08-sessions.md, A link's end is a type).
    pub(crate) fn impostor(&mut self, outcome: ProcessOutcome, lost: &[LinkLost]) {
        if !matches!(outcome, ProcessOutcome::Failed { .. }) {
            self.failures
                .push(CheckFailure::ImpostorNotRefused { outcome });
        }
        if lost.is_empty() {
            self.failures.push(CheckFailure::ImpostorSilent);
        }
        let wrong_key = LinkLossCause::Link(UnlinkReason::WrongTlsKey);
        for &LinkLost { cause } in lost {
            if cause != wrong_key {
                self.failures
                    .push(CheckFailure::ImpostorNotWrongKey { cause });
            }
        }
    }

    /// Checks that each input a host logged, `logged`, took effect in its stamp tick, or in the next
    /// tick as the host read it, when that came after its stamp (05-protocol-spec.md, Applied
    /// tick): an input that comes late was held up by its client or its link, as a stall of
    /// either holds a stamped input back, and the host places it at once. No input of the check's
    /// bots fills a tick, so none goes past that tick.
    pub(crate) fn applied(&mut self, logged: &[InputLogged]) {
        for &InputLogged {
            player_slot,
            stamp,
            tick,
            next_tick,
            ..
        } in logged
        {
            if tick != stamp.max(next_tick) {
                self.failures.push(CheckFailure::Moved {
                    player_slot,
                    stamp,
                    tick,
                    next_tick,
                });
            }
        }
    }

    /// Checks that the server listened, and listed its session on the relay by the join it listens
    /// by, and that its last listing says the session ended.
    pub(crate) fn listened(&mut self, listening: &[Listening], listed: &SessionListings) {
        match (listening.first(), &listed.joined_by) {
            (None, _) => self.failures.push(CheckFailure::NeverListened),
            (Some(_), None) => self.failures.push(CheckFailure::NeverListed),
            (Some(listening), Some(listing)) => {
                let fields = listing.fields();
                let join = (
                    fields.address,
                    fields.tls_key,
                    listing.server_key(),
                    fields.tick_hz,
                );
                let listens = (
                    listening.address,
                    listening.tls_key,
                    &listening.server_key,
                    listening.tick_hz,
                );
                if join != listens {
                    self.failures.push(CheckFailure::ListedElsewhere);
                }
            }
        }
        let last = listed.last.as_ref().map(|listing| listing.fields().phase);
        if last != Some(ListingPhase::Ended) {
            self.failures.push(CheckFailure::NotUnlisted { last });
        }
    }

    /// Checks that each bot process learned its player slot and, when it ran to its end, sent every
    /// order of its script, and that the session's log, `logged`, holds exactly the inputs the
    /// bots sent and kept.
    pub(crate) fn orders(&mut self, logged: &[AppliedInput], bots: &[BotEvents]) {
        let mut sent = BTreeMap::<(PlayerSlot, Tick), usize>::new();
        for events in bots {
            let bot = events.bot;
            let Some(MatchStarted { player_slot, .. }) = events.started else {
                self.failures.push(CheckFailure::NoPlayerSlot { bot });
                continue;
            };
            for &OrdersSent { stamp, orders, .. } in &events.kept {
                *sent.entry((player_slot, stamp)).or_default() += orders;
            }
            let count: usize = events.sent.iter().map(|sent| sent.orders).sum();
            if events.whole && count != events.scripted {
                self.failures.push(CheckFailure::OrderCount {
                    bot,
                    sent: count,
                    scripted: events.scripted,
                });
            }
        }
        let mut by_stamp = BTreeMap::<(PlayerSlot, Tick), usize>::new();
        for input in logged {
            *by_stamp
                .entry((input.player_slot, input.stamp))
                .or_default() += 1;
        }
        let keys: BTreeSet<_> = sent.keys().chain(by_stamp.keys()).collect();
        for &(player_slot, stamp) in keys {
            let sent = sent.get(&(player_slot, stamp)).copied().unwrap_or(0);
            let logged = by_stamp.get(&(player_slot, stamp)).copied().unwrap_or(0);
            if sent != logged {
                self.failures.push(CheckFailure::Unlogged {
                    player_slot,
                    stamp,
                    sent,
                    logged,
                });
            }
        }
    }

    /// Checks that the host of `session` wrote the session log, and that the verifier replayed
    /// it to the host's final hash.
    pub(crate) fn hash(
        &mut self,
        session: SessionKind,
        written: Option<&SessionWritten>,
        verified: Option<&Verified>,
    ) {
        let Some(written) = written else {
            self.failures.push(CheckFailure::NoLog { session });
            return;
        };
        match verified {
            None => self.failures.push(CheckFailure::NotVerified { session }),
            Some(verified) if verified.hash != written.hash => {
                self.failures.push(CheckFailure::OtherHash {
                    session,
                    host: written.hash,
                    verifier: verified.hash,
                });
            }
            Some(_) => {}
        }
    }

    /// The failures found, less each that follows from another: with a session's host that did
    /// not succeed, its missing session log, vitals and final hash; with its verifier that did
    /// not, the final hash.
    pub(crate) fn failures(&self) -> impl Iterator<Item = &CheckFailure> {
        let ended = |of: Process| {
            self.failures.iter().any(
                |failure| matches!(failure, CheckFailure::Ended { process, .. } if *process == of),
            )
        };
        self.failures.iter().filter(move |failure| match failure {
            CheckFailure::NoLog { session } | CheckFailure::NoVitals { session } => {
                !ended(session.host())
            }
            CheckFailure::NotVerified { session } => {
                !ended(session.host()) && !ended(session.verifier())
            }
            _ => true,
        })
    }

    /// The last sample of each process that logged one, in the order the check read them.
    pub(crate) fn samples(&self) -> &[LastSample] {
        &self.samples
    }
}

#[cfg(test)]
mod tests;
