use std::io;
use std::sync::Arc;
use std::time::Duration;

use campfire_platform::{ProcessCounts, ProcessReading};
use campfire_vitals::{
    AllocatorCounts, Counter, CountingAllocator, LogCounts, ProcessReader, ProcessSection,
    SampleWindow,
};

/// The process's own vitals: its heap, as the counting allocator that is its global allocator
/// counts it, the events its log took at Warn and Error and the lines it lost, and what the OS
/// counts of it, read once at each sample (02-engine-core.md, A counting allocator ships;
/// 02-engine-core.md, The process's own counts from the OS). One app of the process holds it.
#[derive(Debug)]
pub struct ProcessVitals {
    allocator: &'static CountingAllocator,
    log: Arc<LogCounts>,
    os: ProcessCounts,
    heap: AllocatorCounts,
    reading: ProcessReading,
    allocations: Counter,
    frees: Counter,
    bytes_allocated: Counter,
    warnings: Counter,
    errors: Counter,
    log_lines_lost: Counter,
    user_time_ns: Counter,
    system_time_ns: Counter,
    minor_faults: Counter,
    major_faults: Counter,
    voluntary_switches: Counter,
    involuntary_switches: Counter,
    storage_read_bytes: Counter,
    storage_written_bytes: Counter,
}

impl ProcessVitals {
    /// The vitals of the process whose global allocator is `allocator` and whose log counts into
    /// `log`, from its first reading.
    pub fn open(allocator: &'static CountingAllocator, log: Arc<LogCounts>) -> io::Result<Self> {
        let mut os = ProcessCounts::open()?;
        let reading = os.read()?;
        let mut vitals = Self {
            allocator,
            log,
            os,
            heap: AllocatorCounts::default(),
            reading,
            allocations: Counter::default(),
            frees: Counter::default(),
            bytes_allocated: Counter::default(),
            warnings: Counter::default(),
            errors: Counter::default(),
            log_lines_lost: Counter::default(),
            user_time_ns: Counter::default(),
            system_time_ns: Counter::default(),
            minor_faults: Counter::default(),
            major_faults: Counter::default(),
            voluntary_switches: Counter::default(),
            involuntary_switches: Counter::default(),
            storage_read_bytes: Counter::default(),
            storage_written_bytes: Counter::default(),
        };
        vitals.advance(allocator.counts(), reading);
        // Each window starts at the first reading, not at the process's start.
        vitals.take(SampleWindow::Second);
        vitals.take(SampleWindow::Period);
        Ok(vitals)
    }

    fn advance(&mut self, heap: AllocatorCounts, reading: ProcessReading) {
        self.heap = heap;
        self.reading = reading;
        self.allocations.advance_to(heap.allocations);
        self.frees.advance_to(heap.frees);
        self.bytes_allocated.advance_to(heap.bytes_allocated);
        self.warnings.advance_to(self.log.warnings.total());
        self.errors.advance_to(self.log.errors.total());
        self.log_lines_lost.advance_to(self.log.lines_lost.total());
        self.user_time_ns.advance_to(Self::nanos(reading.user_time));
        self.system_time_ns
            .advance_to(Self::nanos(reading.system_time));
        if let Some(faults) = reading.faults {
            self.minor_faults.advance_to(faults.minor);
            self.major_faults.advance_to(faults.major);
        }
        if let Some(switches) = reading.switches {
            self.voluntary_switches.advance_to(switches.voluntary);
            self.involuntary_switches.advance_to(switches.involuntary);
        }
        if let Some(storage) = reading.storage {
            self.storage_read_bytes.advance_to(storage.read);
            self.storage_written_bytes.advance_to(storage.written);
        }
    }

    /// The window's increase of `counter`, when the OS keeps its count.
    const fn kept(kept: bool, counter: &mut Counter, window: SampleWindow) -> Option<u64> {
        if kept {
            Some(counter.take(window))
        } else {
            None
        }
    }

    fn nanos(time: Duration) -> u64 {
        u64::try_from(time.as_nanos()).expect("a process's time under 584 years")
    }
}

impl ProcessReader for ProcessVitals {
    fn read(&mut self) -> io::Result<()> {
        let reading = self.os.read()?;
        self.advance(self.allocator.counts(), reading);
        Ok(())
    }

    fn take(&mut self, window: SampleWindow) -> ProcessSection {
        let reading = &self.reading;
        ProcessSection {
            heap_live_bytes: self.heap.live_bytes(),
            allocations: self.allocations.take(window),
            frees: self.frees.take(window),
            bytes_allocated: self.bytes_allocated.take(window),
            warnings: self.warnings.take(window),
            errors: self.errors.take(window),
            log_lines_lost: self.log_lines_lost.take(window),
            resident_bytes: reading.resident_bytes,
            user_time_ns: self.user_time_ns.take(window),
            system_time_ns: self.system_time_ns.take(window),
            minor_faults: Self::kept(reading.faults.is_some(), &mut self.minor_faults, window),
            major_faults: Self::kept(reading.faults.is_some(), &mut self.major_faults, window),
            voluntary_switches: Self::kept(
                reading.switches.is_some(),
                &mut self.voluntary_switches,
                window,
            ),
            involuntary_switches: Self::kept(
                reading.switches.is_some(),
                &mut self.involuntary_switches,
                window,
            ),
            storage_read_bytes: Self::kept(
                reading.storage.is_some(),
                &mut self.storage_read_bytes,
                window,
            ),
            storage_written_bytes: Self::kept(
                reading.storage.is_some(),
                &mut self.storage_written_bytes,
                window,
            ),
        }
    }
}

#[cfg(test)]
mod tests;
