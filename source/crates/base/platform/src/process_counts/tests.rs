use std::hint::black_box;
use std::time::Instant;

use super::*;

#[test]
fn the_process_reads_its_own_counts_and_they_grow() {
    /// The longest the test works for its CPU time to grow: past Windows' clock tick of
    /// 15.6 ms, which its counts move by, and a guard a run that works never reaches.
    const PATIENCE: Duration = Duration::from_secs(1);
    let mut counts = ProcessCounts::open().unwrap();
    let first = counts.read().unwrap();
    // A process running this test holds at least a page.
    assert!(first.resident_bytes >= 4096, "{first:?}");
    let cpu = |reading: &ProcessReading| reading.user_time + reading.system_time;
    // The process works until its CPU time moves, which a fresh process may read as zero.
    let started = Instant::now();
    let mut work = 0_u64;
    let second = loop {
        for step in 0..100_000 {
            work = black_box(work.wrapping_add(step));
        }
        let reading = counts.read().unwrap();
        if cpu(&reading) > cpu(&first) || started.elapsed() > PATIENCE {
            break reading;
        }
    };
    assert!(cpu(&second) > cpu(&first), "{first:?} then {second:?}");
    assert!(second.user_time >= first.user_time);
    if let (Some(before), Some(after)) = (first.faults, second.faults) {
        assert!(after.minor >= before.minor);
        assert!(after.major >= before.major);
    }
    if let (Some(before), Some(after)) = (first.storage, second.storage) {
        assert!(after.read >= before.read);
    }
    // Each OS keeps the counts its meaning allows: Unix the faults and switches, Linux and
    // macOS the storage's bytes; Windows none of the three.
    assert_eq!(second.faults.is_some(), cfg!(unix));
    assert_eq!(second.switches.is_some(), cfg!(unix));
}
