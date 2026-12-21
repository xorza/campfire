use std::collections::VecDeque;
use std::time::{Duration, Instant};

use bevy_ecs::world::World;
use campfire_protocol::{Checkpoint, CheckpointBegun, SnapshotFingerprint};
use campfire_sim::{EntityIndex, StateDelta, StateRegistry};
use campfire_threads::{Exchange, Job, Unanswered};
use campfire_vitals::{Counter, SampleWindow};

use crate::faults::error::SnapshotWriteError;
use crate::server::snapshot_dir::SnapshotDir;

/// The thread that takes a session's checkpoints off the main thread. It holds its own copy of
/// the match's state, which starts as a full copy and which each delta the main thread sends
/// brings up to the boundary it was made at; for a checkpoint, it then snapshots and hashes that
/// copy, writes the snapshot durably into the session's `snapshots`, named by its fingerprint in
/// hex, and gives the record back for the main thread's session to sign and log. It takes one delta
/// at a time, and gives each back for the next; one made while another is on the thread waits in
/// order, so the main thread waits for the thread only once `MAX_QUEUED` wait, a disk that many
/// boundaries behind (08-sessions.md, Four checkpoints wait for the thread, and a fifth waits for
/// the disk).
#[derive(Debug)]
pub(crate) struct CheckpointThread {
    exchange: Exchange<CheckpointWork, Returned>,

    /// The deltas made while one was on the thread, in order: each goes as the one before comes
    /// back, so a queued one means one is on the thread.
    queued: VecDeque<CheckpointWork>,
    /// Jobs given back, whose buffers the next queued delta reuses.
    spares: Vec<CheckpointWork>,
    /// The deltas that queued (02-engine-core.md, A worker counts what it skipped and what it held
    /// back).
    held_back: Counter,
}

/// What the main thread sends the checkpoint thread: the state changed since the last job, the
/// whole state for the first, and the checkpoint begun at the boundary the delta was made at,
/// when one was.
#[derive(Debug, Default)]
struct CheckpointWork {
    begun: Option<CheckpointBegun>,
    delta: StateDelta,
}

/// What a delta sent came back as.
#[derive(Debug)]
pub(crate) enum Returned {
    /// The copy follows it; no checkpoint was begun there.
    Applied,
    /// The checkpoint begun there: its record, its snapshot written.
    Taken(Checkpoint),
    /// The checkpoint begun there, whose snapshot was not written.
    Failed(SnapshotWriteError),
}

/// The checkpoint thread's copy of the match's state, and what it takes checkpoints with.
#[derive(Debug)]
struct CheckpointCopy {
    registry: StateRegistry,
    snapshots: SnapshotDir,
    world: World,
    /// The snapshot of the last checkpoint, kept between checkpoints.
    snapshot: Vec<u8>,
}

impl CheckpointThread {
    /// The most deltas that wait behind the one on the thread, each a copy of the state changed
    /// since the last.
    pub(crate) const MAX_QUEUED: usize = 4;

    /// Starts the thread of a session whose state types `registry` holds and whose whole state
    /// `base` holds, writing snapshots into `snapshots`. The base is the first delta sent.
    pub(crate) fn start(registry: StateRegistry, base: StateDelta, snapshots: SnapshotDir) -> Self {
        let mut world = World::new();
        world.init_resource::<EntityIndex>();
        let mut copy = CheckpointCopy {
            registry,
            snapshots,
            world,
            snapshot: Vec::new(),
        };
        let mut exchange = Exchange::start(Job::Checkpoints, move |job: &mut CheckpointWork| {
            copy.run(job)
        });
        exchange.send(|job| job.delta = base);
        Self {
            exchange,
            queued: VecDeque::new(),
            spares: Vec::new(),
            held_back: Counter::default(),
        }
    }

    /// Whether a delta was sent and has not come back.
    pub(crate) const fn is_pending(&self) -> bool {
        self.exchange.is_pending()
    }

    /// Sends the state changed since the last delta, which `write` writes into a delta, the
    /// buffers of one given back; with the checkpoint `begun` at the boundary it is made at, when
    /// one was. With a delta on the thread, it waits behind it; with `MAX_QUEUED` waiting, the
    /// main thread first waits for the one on the thread, whose answer it gives back for the
    /// caller to record.
    #[must_use]
    pub(crate) fn send(
        &mut self,
        begun: Option<CheckpointBegun>,
        write: impl FnOnce(&mut StateDelta),
    ) -> Option<Returned> {
        if !self.exchange.is_pending() {
            debug_assert!(
                self.queued.is_empty(),
                "a queued delta waits for one on the thread"
            );
            self.exchange.send(|job| {
                job.begun = begun;
                write(&mut job.delta);
            });
            return None;
        }
        let made_room = if self.queued.len() == Self::MAX_QUEUED {
            self.wait()
        } else {
            None
        };
        debug_assert!(self.queued.len() < Self::MAX_QUEUED, "the queue has room");
        let mut job = self.spares.pop().unwrap_or_default();
        job.begun = begun;
        write(&mut job.delta);
        self.queued.push_back(job);
        self.held_back.add(1);
        made_room
    }

    /// What the delta on the thread came back as, once it did; the next queued one then goes.
    pub(crate) fn take(&mut self) -> Option<Returned> {
        let returned = self.exchange.take()?;
        self.send_queued();
        Some(returned)
    }

    /// What the delta on the thread came back as, waiting for it; none when none is there. The
    /// next queued one then goes.
    pub(crate) fn wait(&mut self) -> Option<Returned> {
        let returned = self.exchange.wait()?;
        self.send_queued();
        Some(returned)
    }

    /// Waits `wait` at most, in all, for the delta on the thread and each queued behind it, and
    /// gives `record` what each came back as, in order, to its first error; an error too when
    /// one did not come back in time: the thread is then left inside its write, and its drop
    /// joins nothing, as the server exits at the fault (02-engine-core.md, An exit waits two
    /// seconds for a disk).
    pub(crate) fn settle(
        &mut self,
        wait: Duration,
        mut record: impl FnMut(Returned) -> Result<(), SnapshotWriteError>,
    ) -> Result<(), SnapshotWriteError> {
        let deadline = Instant::now() + wait;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.exchange.wait_within(left) {
                Ok(None) => return Ok(()),
                Ok(Some(returned)) => {
                    self.send_queued();
                    record(returned)?;
                }
                Err(Unanswered { .. }) => {
                    self.exchange.leave();
                    return Err(SnapshotWriteError::Unwritten { waited: wait });
                }
            }
        }
    }

    /// The deltas that queued behind one on the thread since the last take of `window`.
    pub(crate) const fn take_held_back(&mut self, window: SampleWindow) -> u64 {
        self.held_back.take(window)
    }

    fn send_queued(&mut self) {
        if let Some(next) = self.queued.pop_front() {
            let spare = self.exchange.send_filled(next);
            self.spares.push(spare);
        }
    }
}

impl CheckpointCopy {
    /// Brings the copy up to `job`'s delta, and takes the checkpoint begun there, when one was.
    fn run(&mut self, job: &mut CheckpointWork) -> Returned {
        self.registry.apply(&job.delta, &mut self.world);
        match job.begun.take() {
            None => Returned::Applied,
            Some(begun) => self
                .take(begun)
                .map_or_else(Returned::Failed, Returned::Taken),
        }
    }

    /// The record of `begun`, of the copy as it stands, once its snapshot is written.
    fn take(&mut self, begun: CheckpointBegun) -> Result<Checkpoint, SnapshotWriteError> {
        let state_hash = self.registry.snapshot(&self.world, &mut self.snapshot);
        let fingerprint = SnapshotFingerprint::of(&self.snapshot);
        self.snapshots.write(&self.snapshot, fingerprint)?;
        Ok(begun.record(state_hash, fingerprint))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use campfire_common::Tick;
    use campfire_protocol::LogCarry;
    use campfire_sim::{IdAllocator, Position};
    use campfire_store::internals::TestDir;
    use campfire_threads::ThreadName;

    use super::*;

    #[test]
    fn deltas_sent_while_one_is_on_the_thread_follow_it_in_order() {
        // The base goes first, and stays on the thread until its answer is taken; the next two
        // deltas, each a unit more, and the checkpoint after the second, queue behind it. They
        // come back in order, and the checkpoint holds the state the main thread had then.
        let registry = StateRegistry::default();
        let mut world = World::new();
        world.init_resource::<EntityIndex>();
        world.init_resource::<IdAllocator>();
        let mut base = StateDelta::default();
        registry.track(&mut world, &mut base);
        let test_dir = TestDir::new();
        let snapshots = SnapshotDir(test_dir.path("snapshots"));
        let mut thread = CheckpointThread::start(registry.clone(), base, snapshots);
        for x in 1..=2 {
            let id = world.resource_mut::<IdAllocator>().allocate();
            world.spawn((id, Position::from((x, 0, 0))));
            let made_room = thread.send(None, |delta| registry.changes(&mut world, delta));
            assert!(made_room.is_none());
        }
        let begun = CheckpointBegun {
            segment: 1,
            tick: Tick::new(3),
            carry: LogCarry::empty(),
        };
        let made_room = thread.send(Some(begun), |delta| registry.changes(&mut world, delta));
        assert!(made_room.is_none());
        assert_eq!(thread.queued.len(), 3);
        assert_eq!(thread.take_held_back(SampleWindow::Second), 3);
        assert_eq!(thread.take_held_back(SampleWindow::Second), 0);
        let mut answers = Vec::new();
        while let Some(returned) = thread.wait() {
            answers.push(returned);
        }
        let [
            Returned::Applied,
            Returned::Applied,
            Returned::Applied,
            Returned::Taken(taken),
        ] = answers.as_slice()
        else {
            panic!("three deltas applied, then the checkpoint: {answers:?}");
        };
        assert_eq!(taken.state_hash, registry.hash(&world));
        assert_eq!(taken.tick, Tick::new(3));
        assert!(thread.queued.is_empty() && !thread.is_pending());
    }

    #[test]
    fn a_delta_past_the_queue_s_bound_waits_for_the_one_on_the_thread() {
        // The base stays on the thread while `MAX_QUEUED` deltas queue behind it, none waiting;
        // the next waits for the base, gives back its answer, and takes the place it leaves, as
        // the first queued goes to the thread.
        let registry = StateRegistry::default();
        let mut world = World::new();
        world.init_resource::<EntityIndex>();
        let mut base = StateDelta::default();
        registry.track(&mut world, &mut base);
        let test_dir = TestDir::new();
        let snapshots = SnapshotDir(test_dir.path("snapshots"));
        let mut thread = CheckpointThread::start(registry.clone(), base, snapshots);
        for _ in 0..CheckpointThread::MAX_QUEUED {
            let made_room = thread.send(None, |delta| registry.changes(&mut world, delta));
            assert!(made_room.is_none());
        }
        let made_room = thread.send(None, |delta| registry.changes(&mut world, delta));
        assert!(
            matches!(made_room, Some(Returned::Applied)),
            "{made_room:?}"
        );
        assert_eq!(thread.queued.len(), CheckpointThread::MAX_QUEUED);
        assert!(thread.is_pending());
        let held_back = u64::try_from(CheckpointThread::MAX_QUEUED + 1).unwrap();
        assert_eq!(thread.take_held_back(SampleWindow::Second), held_back);
        let mut answers = 0;
        while thread.wait().is_some() {
            answers += 1;
        }
        assert_eq!(answers, CheckpointThread::MAX_QUEUED + 1);
    }

    #[test]
    fn a_settle_gives_each_answer_in_order_and_leaves_a_thread_that_does_not_answer_in_time() {
        // The thread answers its first delta, and waits inside its second for a word that
        // comes after the bound, as a snapshot's write on a disk that stopped answering.
        let (word, wait) = mpsc::channel::<()>();
        let mut jobs = 0;
        let exchange = Exchange::start(
            ThreadName::fixture("stalls"),
            move |_: &mut CheckpointWork| {
                jobs += 1;
                if jobs == 2 {
                    wait.recv().ok();
                }
                Returned::Applied
            },
        );
        let mut thread = CheckpointThread {
            exchange,
            queued: VecDeque::from([CheckpointWork::default()]),
            spares: Vec::new(),
            held_back: Counter::default(),
        };
        thread.exchange.send(|_| {});
        let bound = Duration::from_millis(20);
        let mut answers = 0;
        let start = Instant::now();
        let settled = thread.settle(bound, |returned| {
            assert!(matches!(returned, Returned::Applied), "{returned:?}");
            answers += 1;
            Ok(())
        });
        assert!(
            matches!(settled, Err(SnapshotWriteError::Unwritten { waited }) if waited == bound),
            "{settled:?}"
        );
        assert!(start.elapsed() >= bound);
        assert_eq!(answers, 1);
        assert!(thread.queued.is_empty() && thread.is_pending());
        // Left, the thread's drop returns while it waits.
        drop(thread);
        drop(word);
    }
}
