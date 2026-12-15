use std::fs;
use std::io;
use std::panic::{self, AssertUnwindSafe};
use std::sync::mpsc;

use campfire_threads::internals::Spin;
use campfire_vitals::{PeakSummary, SampleWindow};

use crate::test_dir::TestDir;

use super::*;
use crate::append_writer::append_watch::AppendSection;
use crate::durable_file::error::DurableError;

/// A file whose appends or syncs fail, as its flags say.
#[derive(Debug)]
struct FailingFile {
    append: bool,
    sync: bool,
}

impl AppendFile for FailingFile {
    fn append(&mut self, _: &[u8]) -> io::Result<()> {
        if self.append {
            return Err(io::Error::other("append failed"));
        }
        Ok(())
    }

    fn sync(&mut self) -> io::Result<()> {
        if self.sync {
            return Err(io::Error::other("sync failed"));
        }
        Ok(())
    }
}

/// A file whose each sync tells `entered` it began, after the writer started its clock, unless the
/// test stopped listening, then waits for the test's word on `gate`.
#[derive(Debug)]
struct GatedFile {
    gate: mpsc::Receiver<()>,
    entered: mpsc::Sender<()>,
}

impl AppendFile for GatedFile {
    fn append(&mut self, _: &[u8]) -> io::Result<()> {
        Ok(())
    }

    fn sync(&mut self) -> io::Result<()> {
        self.entered.send(()).unwrap_or(());
        self.gate.recv().map_err(io::Error::other)
    }
}

/// How long a test waits for a writer's worker before it fails.
const SETTLE: Duration = Duration::from_secs(10);

/// Sends on its channel when dropped, so a test sees a drop return.
#[derive(Debug)]
struct SendOnDrop(mpsc::Sender<()>);

impl Drop for SendOnDrop {
    fn drop(&mut self) {
        self.0.send(()).unwrap_or(());
    }
}

#[test]
fn a_writer_whose_file_fails_reports_the_failure_once_and_keeps_nothing_after() {
    for (append, sync) in [(true, false), (false, true)] {
        let writer =
            AppendWriter::start(ThreadName::fixture("failing"), FailingFile { append, sync });
        let watch = writer.watch();
        writer.append(1, |out| out.extend_from_slice(b"lost"));
        assert!(watch.wait_settled(SETTLE));
        // Stopped, it takes no record more, and its worker runs on until the close, as a worker
        // ends only so. The failure is taken once, through the watch after a drop, or from the
        // close.
        writer.append(1, |_| unreachable!("a stopped writer takes no record"));
        let mut writer = writer;
        writer.worker.check();
        let failure = if append {
            drop(writer);
            watch.take_failure()
        } else {
            writer.close()
        };
        let step = match &failure {
            Some(AppendError::Write(error)) => (true, false, error.to_string()),
            Some(AppendError::Sync(error)) => (false, true, error.to_string()),
            other => panic!("the file's failure is reported: {other:?}"),
        };
        let message = if append {
            "append failed"
        } else {
            "sync failed"
        };
        assert_eq!(step, (append, sync, message.to_owned()));
        assert!(watch.take_failure().is_none());
        assert_eq!(watch.durable(), 0);
        assert!(watch.is_settled());
    }
}

#[test]
fn a_writer_is_settled_once_its_records_are_synced_and_keeps_its_slowest_sync() {
    // Any sync that takes time is slow here, so the one the worker times is kept with no wait
    // of the test's, and the bound's edge is 0 ns.
    let (sync, gate) = mpsc::channel();
    let (entered, in_sync) = mpsc::channel();
    let bounds = AppendBounds {
        slow_after: Duration::ZERO,
        ..AppendWriter::BOUNDS
    };
    let writer = AppendWriter::start_bounded(
        ThreadName::fixture("gated"),
        GatedFile { gate, entered },
        bounds,
    );
    let watch = writer.watch();
    let shared = &writer.shared;
    assert!(watch.is_settled());
    // A sync of exactly the bound is not slow; one a nanosecond past it is, and is taken once.
    let nanos = Duration::from_nanos;
    shared.note_sync(&mut shared.state.lock(), Duration::ZERO);
    assert_eq!(watch.take_slow_sync(), None);
    shared.note_sync(&mut shared.state.lock(), nanos(1));
    assert_eq!(watch.take_slow_sync(), Some(SlowSync { took: nanos(1) }));
    assert_eq!(watch.take_slow_sync(), None);
    // The slowest since the last one taken is kept, whichever came first.
    for took in [2, 5, 3] {
        shared.note_sync(&mut shared.state.lock(), nanos(took));
    }
    assert_eq!(watch.take_slow_sync(), Some(SlowSync { took: nanos(5) }));

    // The worker times its own sync: held until the test's word, it took time, so it is kept.
    writer.append(1, |out| out.extend_from_slice(b"held"));
    assert!(!watch.is_settled());
    in_sync.recv().unwrap();
    assert!(!watch.wait_settled(Duration::ZERO));
    sync.send(()).unwrap();
    assert!(watch.wait_settled(SETTLE));
    assert_eq!(watch.durable(), 1);
    let slow = watch.take_slow_sync().expect("the held sync took time");
    assert!(slow.took > Duration::ZERO, "{slow:?}");
    assert_eq!(watch.take_slow_sync(), None);
    // Every sync counts, the test's five and the worker's one, and the record's four bytes stood
    // behind the worker until it took them; the next take starts from none behind.
    let vitals = watch.take_vitals(SampleWindow::Second);
    assert_eq!((vitals.records, vitals.bytes), (1, 4));
    assert_eq!(vitals.syncs_ns.map(|syncs| syncs.count.get()), Some(6));
    let bound = 64 << 20;
    assert_eq!(vitals.behind, PeakSummary { peak: 4, bound });
    assert_eq!(
        watch.take_vitals(SampleWindow::Second),
        AppendSection {
            records: 0,
            bytes: 0,
            syncs_ns: None,
            behind: PeakSummary { peak: 0, bound },
        }
    );
    drop(sync);
}

/// Drops `writer` on a thread of its own, and fails the test when the drop has not returned in
/// time, as the drop of a writer that joins a worker whose sync never returns does.
fn drop_returns(writer: AppendWriter) {
    let (returned, dropped) = mpsc::channel();
    let holder = Worker::start(ThreadName::fixture("holder"), move || {
        let _returned = SendOnDrop(returned);
        drop(writer);
    });
    dropped
        .recv_timeout(SETTLE)
        .expect("the drop returns while the sync does not");
    drop(holder);
}

#[test]
fn a_writer_fails_once_its_sync_hangs_or_its_records_wait_past_the_bound() {
    // The bound of the records that wait is 8 bytes, so only the second record of 5 bytes
    // passes it; a sync is hung past 100 ms, at instants the test states, with no wait.
    let hung_after = Duration::from_millis(100);
    let bounds = AppendBounds {
        hung_after,
        max_behind: 8,
        ..AppendWriter::BOUNDS
    };
    for hung in [true, false] {
        let (release, gate) = mpsc::channel();
        let (entered, in_sync) = mpsc::channel();
        let writer = AppendWriter::start_bounded(
            ThreadName::fixture("held"),
            GatedFile { gate, entered },
            bounds,
        );
        let watch = writer.watch();
        writer.append(1, |out| out.extend_from_slice(b"held"));
        in_sync.recv().unwrap();
        let shared = &writer.shared;
        let since = shared.state.lock().running.expect("the sync runs");
        let failure = if hung {
            // At the bound the sync that runs is no failure yet; a nanosecond past it, it is.
            assert!(shared.take_failure(since + hung_after).is_none());
            assert!(!watch.is_settled());
            shared.take_failure(since + hung_after + Duration::from_nanos(1))
        } else {
            // Asked at the instant the sync began, so no time the test's thread lost counts.
            writer.append(1, |out| out.extend_from_slice(b"five!"));
            assert!(shared.take_failure(since).is_none());
            writer.append(1, |out| out.extend_from_slice(b"five!"));
            shared.take_failure(since)
        };
        match (hung, &failure) {
            (true, Some(AppendError::Hung { running })) => {
                assert_eq!(*running, hung_after + Duration::from_nanos(1));
            }
            (false, Some(AppendError::Behind { bytes: 10 })) => {}
            _ => panic!("{hung}: {failure:?}"),
        }
        // Stopped, it takes no record more, and its failure is taken once.
        assert!(watch.is_settled());
        assert!(shared.take_failure(since).is_none());
        writer.append(1, |_| unreachable!("a stopped writer takes no record"));
        if hung {
            // The sync never returns while the test holds its gate, and the writer's drop
            // returns all the same: it leaves the worker, which a join would wait on forever.
            drop_returns(writer);
            assert_eq!(watch.durable(), 0);
            drop(release);
        } else {
            // The sync that returns late fails the writer no more, and counts its record; the
            // worker is out of its write then, so the close joins it.
            release.send(()).unwrap();
            Spin::until("the late sync counts its record", || watch.durable() == 1);
            assert!(writer.close().is_none());
        }
    }
}

#[test]
fn a_writer_that_is_not_stopped_waits_for_its_sync_as_it_drops_for_its_close_wait_at_most() {
    // The sync waits for a word that an opener sends only once the drop began, so a drop that
    // returns found the record synced: it joined the worker, where one that left it returns
    // before the word is sent. Its close waits as long as the test does.
    let bounds = AppendBounds {
        close_wait: SETTLE,
        ..AppendWriter::BOUNDS
    };
    let (release, gate) = mpsc::channel();
    let (entered, in_sync) = mpsc::channel();
    let file = GatedFile { gate, entered };
    let writer = AppendWriter::start_bounded(ThreadName::fixture("held"), file, bounds);
    let watch = writer.watch();
    writer.append(1, |out| out.extend_from_slice(b"held"));
    in_sync.recv().unwrap();
    let shared = Arc::clone(&writer.shared);
    let opener = Worker::start(ThreadName::fixture("opener"), move || {
        Spin::until("the writer closes", || shared.state.lock().closing);
        release.send(()).unwrap();
    });
    drop(writer);
    assert_eq!(watch.durable(), 1);
    assert!(watch.take_failure().is_none());
    drop(opener);

    // A close that waits 10 ms for a sync whose word comes only once it returned: it returns
    // all the same, on the test's thread, where a join of the worker would hang the test, and
    // gives the failure it stopped the writer at, with its record not durable.
    let waited = Duration::from_millis(10);
    let bounds = AppendBounds {
        close_wait: waited,
        ..AppendWriter::BOUNDS
    };
    let (release, gate) = mpsc::channel();
    let (entered, in_sync) = mpsc::channel();
    let file = GatedFile { gate, entered };
    let writer = AppendWriter::start_bounded(ThreadName::fixture("held"), file, bounds);
    let watch = writer.watch();
    writer.append(1, |out| out.extend_from_slice(b"held"));
    in_sync.recv().unwrap();
    let failure = writer.close();
    assert!(
        matches!(failure, Some(AppendError::Unsynced { waited: wait }) if wait == waited),
        "{failure:?}"
    );
    assert_eq!(watch.durable(), 0);
    assert!(watch.is_settled());
    assert!(watch.take_failure().is_none());
    drop(release);
}

#[test]
fn a_writer_dropped_in_a_panic_returns_while_its_sync_does_not() {
    // The worker's sync waits for a word that comes only once the test saw the drop return,
    // and the close's wait is an hour, which a drop in a panic does not wait.
    let bounds = AppendBounds {
        close_wait: Duration::from_secs(3600),
        ..AppendWriter::BOUNDS
    };
    let (release, gate) = mpsc::channel();
    let (returned, dropped) = mpsc::channel();
    let holder = Worker::start(ThreadName::fixture("holder"), move || {
        let _returned = SendOnDrop(returned);
        let (entered, in_sync) = mpsc::channel();
        let file = GatedFile { gate, entered };
        let writer = AppendWriter::start_bounded(ThreadName::fixture("held"), file, bounds);
        writer.append(1, |out| out.extend_from_slice(b"held"));
        in_sync.recv().unwrap();
        // A record that panics as it is written poisons the lock the drop takes.
        writer.append(1, |_| panic!("the holder panics"));
    });
    dropped.recv_timeout(SETTLE).expect("the drop returns");
    // The holder's panic is its own, and no other passed on, which would have aborted.
    let payload = panic::catch_unwind(AssertUnwindSafe(|| drop(holder))).unwrap_err();
    assert_eq!(payload.downcast_ref::<&str>(), Some(&"the holder panics"));
    drop(release);
}

#[test]
fn a_new_file_holds_its_head_then_its_records_and_a_reopen_cuts_a_torn_tail() {
    let dir = TestDir::new();
    let path = dir.root().join("journal");
    let writer = AppendWriter::create(ThreadName::fixture("journal"), &path, b"head/").unwrap();
    let watch = writer.watch();
    for record in [&b"first/"[..], b"", b"third/"] {
        writer.append(1, |out| out.extend_from_slice(record));
    }
    // Two records in one append, as a journal hands a frame's records, count as two.
    writer.append(2, |out| out.extend_from_slice(b"fourth/fifth/"));
    // Dropped, the writer writes and syncs what it holds.
    drop(writer);
    assert_eq!(watch.durable(), 5);
    assert!(watch.take_failure().is_none());
    assert_eq!(fs::read(&path).unwrap(), b"head/first/third/fourth/fifth/");

    // A crash tore the last record: reopened at the end of the whole ones, the file loses the
    // tear and goes on after them.
    fs::write(&path, b"head/first/thi").unwrap();
    let writer = AppendWriter::reopen(ThreadName::fixture("journal"), &path, 11).unwrap();
    writer.append(1, |out| out.extend_from_slice(b"after/"));
    drop(writer);
    assert_eq!(fs::read(&path).unwrap(), b"head/first/after/");

    // A file that is not there does not reopen; one in a directory that is not there is not
    // made.
    assert!(matches!(
        AppendWriter::reopen(ThreadName::fixture("journal"), &dir.root().join("none"), 0),
        Err(PathError {
            error: AppendOpenError::Open(_),
            ..
        })
    ));
    assert!(matches!(
        AppendWriter::create(
            ThreadName::fixture("journal"),
            &dir.root().join("none").join("journal"),
            b""
        ),
        Err(PathError {
            error: AppendOpenError::Create(DurableError::Create(_)),
            ..
        })
    ));
}
