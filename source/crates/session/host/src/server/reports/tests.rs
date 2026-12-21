use std::path::PathBuf;
use std::time::Duration;

use campfire_harness::FixedSession;
use campfire_protocol::internals::TestKey;
use campfire_protocol::{SegmentCount, SessionLog, SessionPrivate};
use campfire_runner::SessionWorld;
use campfire_store::internals::TestDir;
use campfire_test_packages::TestMode;

use super::*;
use crate::server::journal_watch::JournalFrom;
use crate::server::session_dir::SessionDir;

const fn key(tick: u64) -> ReportKey {
    ReportKey {
        tick: Tick::new(tick),
        take: 0,
    }
}

#[test]
fn a_load_drops_the_reports_the_log_has_yet_to_reach_and_keeps_the_rest() {
    let mut world = World::new();
    let mut reports = Reports::new(ClientLayout::at(PathBuf::from("client")));
    reports.asked.push(key(40));
    let reached = PendingReport {
        key: key(20),
        records: 7,
        bytes: 900,
        shape: JournalShape::default(),
    };
    reports.pending.push(reached.clone());
    world.insert_resource(reports);
    Reports::loaded(&mut world);
    let reports = world.resource::<Reports>();
    assert_eq!(reports.asked, []);
    assert_eq!(reports.pending, [reached]);
    // A server of no reports loads too.
    Reports::loaded(&mut World::new());
}

#[test]
fn a_report_marked_before_a_checkpoint_reveals_the_seed_of_its_own_last_segment() {
    // A session of one player on a journal in its data directory, two ticks run, their records
    // still in the journal's buffer.
    let test_dir = TestDir::new();
    let data = ServerDir::open(&test_dir.path("data")).unwrap();
    let session = FixedSession::new(TestMode::Lane.packages(), 1);
    let mut fixed = session.start();
    let id = fixed.game().session().log().session_id();
    let private = SessionPrivate {
        seed_chain: TestKey::seed_chain(SegmentCount::new(4).unwrap()),
    };
    let files = SessionDir::create(&data, id, &private)
        .unwrap()
        .start()
        .unwrap();
    let watch = JournalWatch::keep(
        &mut fixed.game_mut().session_mut(),
        files.journal,
        JournalFrom::Start,
    );
    fixed.step();
    fixed.step();
    let world: &mut World = fixed.game_mut();
    world.insert_resource(watch.clone());
    world.insert_resource(Reports::new(ClientLayout::at(test_dir.path("client"))));
    world.insert_resource(data);

    // A report of tick 1, which the log ran: the frame marks it on the records the journal took,
    // which it hands its writer then, so they are not durable yet and no file is written.
    Reports::take(world, key(1)).unwrap();
    Reports::publish(world);
    let file = format!("client/reports/{id}-1/session.campfire-log");
    assert!(!test_dir.exists(&file));
    let reports = world.resource::<Reports>();
    assert_eq!(reports.asked, []);
    let marked: Vec<_> = reports.pending.iter().map(|report| report.key).collect();
    assert_eq!(marked, [key(1)]);
    let records = reports.pending[0].records;
    assert_eq!(reports.pending[0].shape.last_segment(), 0);

    // A checkpoint before the report is due moves the log on to segment 1, whose seed is not the
    // report's: its file, written once the journal synced its records, holds segment 0 alone and
    // reveals that segment's seed, so it decodes.
    fixed.checkpoint(&mut Vec::new());
    assert_eq!(fixed.game().session().log().segment(), 1);
    assert!(watch.0.wait_settled(Duration::from_secs(10)));
    assert_eq!(watch.0.durable(), records);
    // The frame sends the report to its thread, which writes it.
    Reports::publish(fixed.game_mut());
    let mut reports = fixed.game_mut().resource_mut::<Reports>();
    let settled = reports.thread.settle(Duration::from_secs(10), |done| {
        assert!(matches!(done.job.log, ReportLog::Journal { .. }));
        done.result.unwrap();
    });
    settled.unwrap();
    let report = SessionLog::decode(&test_dir.read(&file)).unwrap();
    assert_eq!(report.session_id(), id);
    assert_eq!((report.segment(), report.next_tick()), (0, Tick::new(2)));
    assert_eq!(report.checkpoints().count(), 0);
    let revealed = report.revealed_seeds().unwrap();
    assert_eq!(revealed.seed(0), Some(&session.seed(0)));
    assert_ne!(session.seed(0), session.seed(1));
}
