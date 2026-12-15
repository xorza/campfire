use campfire_platform::{ContextSwitches, PageFaults};

use super::*;

static ALLOCATOR: CountingAllocator = CountingAllocator::new();

/// Past any count the test's process reached before, which its vitals' first reading took: 34
/// years of time, whose nanoseconds a `u64` still holds.
const PAST: u64 = 1 << 30;

const fn reading(seconds: u64, faults: u64) -> ProcessReading {
    ProcessReading {
        resident_bytes: 4096 * seconds,
        user_time: Duration::from_secs(PAST + seconds),
        system_time: Duration::from_millis(PAST + seconds),
        faults: Some(PageFaults {
            minor: PAST + faults,
            major: PAST,
        }),
        switches: Some(ContextSwitches {
            voluntary: PAST + 10 * faults,
            involuntary: PAST,
        }),
        storage: None,
    }
}

const fn heap(allocations: u64, frees: u64) -> AllocatorCounts {
    AllocatorCounts {
        allocations,
        frees,
        bytes_allocated: 100 * allocations,
        bytes_freed: 100 * frees,
    }
}

#[test]
fn a_section_holds_each_counts_increase_in_its_window_and_the_levels_at_its_end() {
    let log = Arc::new(LogCounts::default());
    let mut vitals = ProcessVitals::open(&ALLOCATOR, Arc::clone(&log)).unwrap();
    log.errors.add(4);
    vitals.advance(heap(10, 4), reading(2, 7));
    vitals.take(SampleWindow::Second);
    vitals.take(SampleWindow::Period);
    log.warnings.add(2);
    log.errors.add(1);
    log.lines_lost.add(7);
    vitals.advance(heap(15, 12), reading(3, 9));
    let second = vitals.take(SampleWindow::Second);
    assert_eq!(
        second,
        ProcessSection {
            // 15 allocations less 12 frees, of 100 bytes each.
            heap_live_bytes: 300,
            allocations: 5,
            frees: 8,
            bytes_allocated: 500,
            // The four errors before the window's start are the first window's.
            warnings: 2,
            errors: 1,
            log_lines_lost: 7,
            resident_bytes: 3 * 4096,
            user_time_ns: 1_000_000_000,
            system_time_ns: 1_000_000,
            minor_faults: Some(2),
            major_faults: Some(0),
            voluntary_switches: Some(20),
            involuntary_switches: Some(0),
            storage_read_bytes: None,
            storage_written_bytes: None,
        }
    );
    vitals.advance(heap(16, 12), reading(4, 9));
    // The period took nothing since the first advance: 16 − 10 allocations, 4 − 2 seconds.
    let period = vitals.take(SampleWindow::Period);
    assert_eq!(period.allocations, 6);
    assert_eq!(period.user_time_ns, 2_000_000_000);
    assert_eq!(period.minor_faults, Some(2));
    assert_eq!(vitals.take(SampleWindow::Second).allocations, 1);
}

#[test]
fn the_process_reads_its_own_heap_and_os_counts() {
    let mut vitals = ProcessVitals::open(&ALLOCATOR, Arc::default()).unwrap();
    // The windows start at the open's reading: nothing counted since.
    let opened = vitals.take(SampleWindow::Period);
    assert_eq!(opened.user_time_ns, 0);
    assert_eq!(opened.system_time_ns, 0);
    assert!(opened.minor_faults.is_none_or(|faults| faults == 0));
    vitals.read().unwrap();
    let section = vitals.take(SampleWindow::Second);
    // The test's global allocator is the system's, so this one counted nothing.
    assert_eq!(section.heap_live_bytes, 0);
    assert_eq!(section.allocations, 0);
    assert!(section.resident_bytes >= 4096, "{section:?}");
}
