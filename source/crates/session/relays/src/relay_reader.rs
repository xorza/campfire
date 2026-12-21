use std::collections::VecDeque;
use std::sync::{Arc, Condvar};
use std::time::Duration;

use campfire_common::{ErrorReport, FullJitter};
use campfire_protocol::{Entropy, NostrEvent, RelayUrl};
use campfire_threads::{Job, Worker, WorkerLock};
use tracing::debug;

use crate::MOST_RELAYS;
use crate::error::LinkError;
use crate::nostr_filter::NostrFilter;
use crate::relay_command::RelayCommand;
use crate::relay_link::RelayLink;
use crate::relay_message::RelayMessage;
use crate::relay_tls::RelayTls;

/// Reads the events of one subscription from each of its relays, a worker for each, and holds
/// them for its holder to take: a relay's link that fails or that the relay closes is opened
/// again after a wait drawn by full jitter, and the events past its bound that its holder has not
/// taken are dropped, the oldest first, and counted. It trusts no event: its holder checks each
/// (05-protocol-spec.md, A relay is trusted for nothing).
#[derive(Debug)]
pub struct RelayReader {
    shared: Arc<ReaderShared>,
    workers: Vec<Worker>,
}

/// What the holder and the workers share.
#[derive(Debug)]
struct ReaderShared {
    held: WorkerLock<Held>,
    /// Notified as the holder closes the reader.
    closing: Condvar,
}

/// The events the workers read and the holder has not taken, the count of those dropped past the
/// bound, and whether the holder closed the reader.
#[derive(Debug, Default)]
struct Held {
    events: VecDeque<NostrEvent>,
    dropped: u64,
    closed: bool,
}

/// What a worker of the reader runs with.
#[derive(Debug)]
struct ReadRelay {
    url: RelayUrl,
    filter: NostrFilter,
    shared: Arc<ReaderShared>,
    /// What its links' keys and masks and its waits between them are drawn from.
    entropy: Entropy,
    tls: RelayTls,
}

/// The subscription's id on each relay.
const SUBSCRIPTION: &str = "campfire";

/// The waits before a relay's link opens again: each failure doubles their bound from 1 s to
/// 32 s.
const RETRIES: FullJitter = FullJitter::new(Duration::from_secs(1), Duration::from_secs(32));

/// The wait after `failures` failures in a row before a link opens again, of the first 8 bytes
/// `entropy` draws.
fn retry_wait(entropy: Entropy, failures: u32) -> Duration {
    let draw = entropy.random();
    RETRIES.wait(
        failures,
        [
            draw[0], draw[1], draw[2], draw[3], draw[4], draw[5], draw[6], draw[7],
        ],
    )
}

impl RelayReader {
    /// The most events it holds that its holder has not taken.
    pub const MOST_HELD: usize = 1024;

    /// How long a link waits at each step of its opening.
    const OPEN_WAIT: Duration = Duration::from_secs(5);

    /// How long a worker waits for a message before it looks whether its reader closed.
    const POLL: Duration = Duration::from_millis(100);

    /// A reader of `filter`'s events on each of `relays`, at most `MOST_RELAYS`, whose links and
    /// waits draw their random bytes from `entropy`.
    pub fn start(relays: Vec<RelayUrl>, filter: &NostrFilter, entropy: Entropy) -> Self {
        assert!(
            relays.len() <= MOST_RELAYS,
            "{} relays, past the {MOST_RELAYS} a reader reads",
            relays.len(),
        );
        let tls = RelayTls::new();
        let shared = Arc::new(ReaderShared {
            held: WorkerLock::new(Held::default()),
            closing: Condvar::new(),
        });
        let workers = (relays.into_iter())
            .map(|url| {
                let relay = ReadRelay {
                    url,
                    filter: filter.clone(),
                    shared: Arc::clone(&shared),
                    entropy,
                    tls: tls.clone(),
                };
                Worker::start(Job::RelayReader, move || relay.run())
            })
            .collect();
        Self { shared, workers }
    }

    /// Moves the events it holds into `out`, in the order it read them.
    pub fn drain(&mut self, out: &mut Vec<NostrEvent>) {
        for worker in &mut self.workers {
            worker.check();
        }
        out.extend(self.shared.held.lock().events.drain(..));
    }

    /// How many events it dropped past its bound since it started.
    pub fn dropped(&self) -> u64 {
        self.shared.held.lock().dropped
    }
}

/// Tells each worker to close and leaves it: a worker waits on a relay, a name's lookup among it,
/// which nothing wakes, so it ends as its wait does.
impl Drop for RelayReader {
    fn drop(&mut self) {
        self.shared.held.lock_to_close().closed = true;
        self.shared.closing.notify_all();
        for worker in &mut self.workers {
            worker.leave();
        }
    }
}

impl ReadRelay {
    /// Reads the relay until the reader closes: a link, its subscription and its events, then a
    /// wait before the next link once one fails.
    fn run(self) {
        let mut failures = 0;
        while !self.closed() {
            match self.read(&mut failures) {
                Ok(()) => return,
                Err(failure) => {
                    let report = ErrorReport::of(&failure);
                    debug!(relay = %self.url, error = %report, "a relay's link fails");
                }
            }
            let wait = retry_wait(self.entropy, failures);
            failures = failures.saturating_add(1);
            self.shared
                .held
                .wait_for(&self.shared.closing, wait, |held| held.closed);
        }
    }

    /// One link's life: opens it, subscribes, which starts the count of `failures` again, and holds
    /// each event of the subscription until the reader closes, which closes the subscription, or
    /// the link fails or the relay closes the subscription.
    fn read(&self, failures: &mut u32) -> Result<(), LinkError> {
        let mut link = RelayLink::open(&self.url, RelayReader::OPEN_WAIT, self.entropy, &self.tls)?;
        link.send(RelayCommand::Req {
            subscription: SUBSCRIPTION,
            filter: &self.filter,
        })?;
        *failures = 0;
        loop {
            if self.closed() {
                return link.send(RelayCommand::Close(SUBSCRIPTION));
            }
            match link.receive(RelayReader::POLL)? {
                Some(RelayMessage::Event {
                    subscription,
                    event,
                }) if subscription == SUBSCRIPTION => self.hold(event),
                Some(RelayMessage::Closed { reason, .. }) => {
                    debug!(relay = %self.url, reason, "a relay closes the subscription");
                    return Err(LinkError::Closed);
                }
                _ => {}
            }
        }
    }

    /// Holds `event` for the holder, dropping the oldest past the bound.
    fn hold(&self, event: NostrEvent) {
        let mut held = self.shared.held.lock();
        if held.events.len() == RelayReader::MOST_HELD {
            held.events.pop_front();
            held.dropped += 1;
        }
        held.events.push_back(event);
    }

    fn closed(&self) -> bool {
        self.shared.held.lock().closed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_retry_waits_its_draws_share_of_its_bound() {
        // Eight bytes of 0x80 are the share 0x8080_8080_8080_8080 / 2^64 = 128/255 (1 - 2^-64) of
        // the bound: of 1 s at the first failure, 1e9 * 128 / 255 ns less a 2^-64 part, floored,
        // 501,960,784 ns; at the sixth, the bound is the longest, 32 s, so 32 times as long, less
        // the floor's part.
        let entropy = Entropy::Fixed(0x80);
        assert_eq!(retry_wait(entropy, 0), Duration::from_nanos(501_960_784));
        assert_eq!(retry_wait(entropy, 5), Duration::from_nanos(16_062_745_098));
        assert_eq!(retry_wait(entropy, 9), retry_wait(entropy, 5));
        assert_eq!(retry_wait(Entropy::Fixed(0), 5), Duration::ZERO);
    }
}
