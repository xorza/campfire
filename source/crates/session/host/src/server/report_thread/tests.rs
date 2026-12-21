use campfire_store::internals::TestDir;

use super::*;

#[test]
fn reports_queue_behind_the_one_on_the_thread_and_one_past_the_queue_is_refused() {
    // A replayed log of 3 bytes, and a job for each of 10 report folders: the first goes on the
    // thread, the next 8 wait as no answer is taken, and the 10th is given back.
    let test_dir = TestDir::new();
    test_dir.write("source.campfire-log", [7, 0, 9]);
    let job = |at: usize| ReportJob {
        dir: ReportDir::at(test_dir.path(format!("reports/{at}"))),
        log: ReportLog::Replayed {
            source: test_dir.path("source.campfire-log"),
        },
    };
    let mut thread = ReportThread::start();
    for at in 0..=ReportThread::QUEUE {
        assert!(thread.send(job(at)).is_ok(), "{at}");
    }
    let Err(refused) = thread.send(job(9)) else {
        panic!("the queue is full");
    };
    assert_eq!(refused.path(), test_dir.path("reports/9"));
    // Each waiting one is written in its order, a copy of the source, its folder made first.
    let mut written = Vec::new();
    let settled = thread.settle(Duration::from_secs(10), |done| {
        done.result.unwrap();
        written.push(done.job.dir.path().to_owned());
    });
    settled.unwrap();
    let expected: Vec<_> = (0..=8)
        .map(|at| test_dir.path(format!("reports/{at}")))
        .collect();
    assert_eq!(written, expected);
    for at in 0..=8 {
        let file = format!("reports/{at}/session.campfire-log");
        assert_eq!(test_dir.read(file), [7, 0, 9]);
    }
    assert!(!test_dir.exists("reports/9"));
    // A source that does not read is the report's error, and the thread takes the next.
    let missing = ReportJob {
        dir: ReportDir::at(test_dir.path("reports/missing")),
        log: ReportLog::Replayed {
            source: test_dir.path("gone.campfire-log"),
        },
    };
    thread.send(missing).unwrap();
    thread.send(job(10)).unwrap();
    let mut results = Vec::new();
    let settled = thread.settle(Duration::from_secs(10), |done| {
        results.push(matches!(done.result, Err(ReportPublishError::Replayed(_))));
    });
    settled.unwrap();
    assert_eq!(results, [true, false]);
    assert!(!test_dir.exists("reports/missing/session.campfire-log"));
    assert_eq!(test_dir.read("reports/10/session.campfire-log"), [7, 0, 9]);
}
