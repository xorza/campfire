use std::time::{Duration, Instant};

use campfire_protocol::NostrEvent;
use campfire_threads::{CloseWait, Job, LatestWriter};

use crate::error::{PublishCause, RelayFailure, RelayPublishError};
use crate::relay_command::RelayCommand;
use crate::relay_link::RelayLink;
use crate::relay_message::RelayMessage;
use crate::relay_url::RelayUrl;

/// Publishes the newest event it is given to each of its relays, on a worker of its own, so no
/// frame waits on a relay: an event it has not sent yet is replaced by a newer one, a relay's
/// link is opened again for each event while it fails, and its close sends the event it holds
/// within a wait, as a server's last listing (lobby.md, A listing expires).
#[derive(Debug)]
pub struct RelayWriter {
    writer: LatestWriter<NostrEvent, RelayPublishError>,
}

/// A relay of the writer, and its link while it holds one.
#[derive(Debug)]
struct WrittenRelay {
    url: RelayUrl,
    link: Option<RelayLink>,
}

impl RelayWriter {
    /// How long the writer waits for a relay at each step: a link's opening, and its answer.
    pub const WAIT: Duration = Duration::from_secs(5);

    /// The prefix of a relay's refusal that says it holds the event, or one in its place (NIP-01).
    const DUPLICATE: &str = "duplicate:";

    /// How long its close waits for its last event to reach the relays.
    pub const CLOSE_WAIT: Duration = Duration::from_secs(2);

    /// A writer to each of `relays`.
    pub fn start(relays: Vec<RelayUrl>) -> Self {
        let mut relays: Vec<WrittenRelay> = (relays.into_iter())
            .map(|url| WrittenRelay { url, link: None })
            .collect();
        let writer = LatestWriter::start(
            Job::RelayWriter,
            move |event: &NostrEvent| Self::publish(&mut relays, event),
            CloseWait {
                wait: Self::CLOSE_WAIT,
                unwritten: |waited| RelayPublishError::Unwritten { waited },
            },
        );
        Self { writer }
    }

    /// Hands `event` to the worker, in place of one it has not sent yet.
    pub fn give(&self, event: NostrEvent) {
        self.writer.give(event);
    }

    /// Why the last event that failed since the last call did not reach every relay.
    pub fn take_failure(&self) -> Option<RelayPublishError> {
        self.writer.take_failure()
    }

    /// Sends `event` to each of `relays`, opening a link where one has none, and waits for each
    /// relay's answer; the relays that did not take it.
    fn publish(relays: &mut [WrittenRelay], event: &NostrEvent) -> Result<(), RelayPublishError> {
        let mut failures = Vec::new();
        for relay in relays {
            if let Err(cause) = Self::publish_to(relay, event) {
                relay.link = None;
                failures.push(RelayFailure {
                    relay: relay.url.clone(),
                    cause,
                });
            }
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(RelayPublishError::Relays { failures })
        }
    }

    /// Sends `event` to `relay` and waits for its answer. A relay that answers it holds the event,
    /// or one that takes its place, by NIP-01's prefix `duplicate:`, took it: a server restarted
    /// in the second of its last listing signs one the relay keeps the last in place of.
    fn publish_to(relay: &mut WrittenRelay, event: &NostrEvent) -> Result<(), PublishCause> {
        let link = match &mut relay.link {
            Some(link) => link,
            None => relay
                .link
                .insert(RelayLink::open(&relay.url, Self::WAIT).map_err(PublishCause::Link)?),
        };
        link.send(RelayCommand::Event(event))
            .map_err(PublishCause::Link)?;
        let until = Instant::now() + Self::WAIT;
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
                    return if accepted || reason.starts_with(Self::DUPLICATE) {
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

#[cfg(test)]
mod tests;
