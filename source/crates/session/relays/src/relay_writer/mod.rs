use std::mem;
use std::num::NonZeroUsize;
use std::time::{Duration, Instant};

use campfire_protocol::{Entropy, NostrEvent, NostrWriter, RelayUrl};
use campfire_threads::{CloseWait, Job, LatestWriter, WriterKeeps};

use crate::MOST_RELAYS;
use crate::error::{PublishCause, RelayFailure, RelayPublishError};
use crate::relay_command::RelayCommand;
use crate::relay_link::RelayLink;
use crate::relay_message::RelayMessage;
use crate::relay_tls::RelayTls;

/// Publishes the newest events it is given to each of its relays, in order, on a worker for each,
/// so no frame waits on a relay and no relay on another: of the events a relay's worker has not
/// sent yet it keeps the newest, as many as it was started to keep, one for a listing that
/// replaces the last, a relay's link is opened again for each event while it fails, and its close
/// sends the events each holds within one wait, as a server's last listing (05-protocol-spec.md,
/// A listing expires).
#[derive(Debug)]
pub struct RelayWriter {
    relays: Vec<WrittenRelay>,
}

/// A relay of the writer, and the worker that sends it the writer's events.
#[derive(Debug)]
struct WrittenRelay {
    url: RelayUrl,
    writer: LatestWriter<NostrEvent, PublishCause>,
}

/// What a relay's worker holds: its relay, its link while it holds one, and what a link opens with.
#[derive(Debug)]
struct RelaySender {
    url: RelayUrl,
    link: Option<RelayLink>,
    tls: RelayTls,
    entropy: Entropy,
}

impl RelayWriter {
    /// How long the writer waits for a relay at each step: a link's opening, and its answer.
    pub const WAIT: Duration = Duration::from_secs(5);

    /// The prefix of a relay's refusal that says it holds the event, or one in its place (NIP-01).
    const DUPLICATE: &str = "duplicate:";

    /// How long its close waits for its last event to reach the relays.
    pub const CLOSE_WAIT: Duration = Duration::from_secs(2);

    /// A writer to each of `relays`, at most `MOST_RELAYS`, which keeps for each at most `most`
    /// events it has not sent, and whose links draw their random bytes from `entropy`.
    pub fn start(relays: Vec<RelayUrl>, most: NonZeroUsize, entropy: Entropy) -> Self {
        assert!(
            relays.len() <= MOST_RELAYS,
            "{} relays, past the {MOST_RELAYS} a writer writes to",
            relays.len(),
        );
        let tls = RelayTls::new();
        let relays = (relays.into_iter())
            .map(|url| {
                let mut sender = RelaySender {
                    url: url.clone(),
                    link: None,
                    tls: tls.clone(),
                    entropy,
                };
                let write = move |event: &NostrEvent| sender.send(event);
                let keeps = WriterKeeps {
                    most,
                    close: CloseWait {
                        wait: Self::CLOSE_WAIT,
                        unwritten: |waited| PublishCause::Unwritten { waited },
                    },
                };
                let writer = LatestWriter::start(Job::RelayWriter, write, keeps);
                WrittenRelay { url, writer }
            })
            .collect();
        Self { relays }
    }
}

impl RelaySender {
    /// Sends `event` to the relay, opening a link where it holds none, and waits for its answer;
    /// a link that failed is dropped, for the next event to open again. A relay that answers it
    /// holds the event, or one that takes its place, by NIP-01's prefix `duplicate:`, took it: a
    /// server restarted in the second of its last listing signs one the relay keeps the last in
    /// place of.
    fn send(&mut self, event: &NostrEvent) -> Result<(), PublishCause> {
        let sent = self.send_on_link(event);
        if sent.is_err() {
            self.link = None;
        }
        sent
    }

    fn send_on_link(&mut self, event: &NostrEvent) -> Result<(), PublishCause> {
        let link = match &mut self.link {
            Some(link) => link,
            None => self.link.insert(
                RelayLink::open(&self.url, RelayWriter::WAIT, self.entropy, &self.tls)
                    .map_err(PublishCause::Link)?,
            ),
        };
        link.send(RelayCommand::Event(event))
            .map_err(PublishCause::Link)?;
        let until = Instant::now() + RelayWriter::WAIT;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(PublishCause::NoAnswer);
            }
            match link.receive(left).map_err(PublishCause::Link)? {
                Some(RelayMessage::Ok {
                    event: id,
                    accepted,
                    reason,
                }) if id == *event.id() => {
                    return if accepted || reason.starts_with(RelayWriter::DUPLICATE) {
                        Ok(())
                    } else {
                        Err(PublishCause::Refused(reason))
                    };
                }
                _ => {}
            }
        }
    }
}

impl NostrWriter for RelayWriter {
    type Failure = RelayPublishError;

    /// Hands `event` to each relay's worker, after those it has not sent yet; past the most it
    /// keeps, in place of the oldest.
    fn give(&self, event: NostrEvent) {
        if let Some((last, others)) = self.relays.split_last() {
            for relay in others {
                relay.writer.give(event.clone());
            }
            last.writer.give(event);
        }
    }

    /// The relays whose last event that failed since the last call did not reach them, each with
    /// why.
    fn take_failure(&self) -> Option<RelayPublishError> {
        let failures: Vec<RelayFailure> = (self.relays.iter())
            .filter_map(|relay| {
                let cause = relay.writer.take_failure()?;
                Some(RelayFailure {
                    relay: relay.url.clone(),
                    cause,
                })
            })
            .collect();
        (!failures.is_empty()).then_some(RelayPublishError { failures })
    }
}

/// Closes each relay's worker within one wait, `CLOSE_WAIT`, not one after another.
impl Drop for RelayWriter {
    fn drop(&mut self) {
        let writers = mem::take(&mut self.relays)
            .into_iter()
            .map(|relay| relay.writer);
        LatestWriter::close_all(writers.collect());
    }
}

#[cfg(test)]
mod tests;
