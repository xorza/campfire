use core::num::NonZeroU32;
use std::io;

use campfire_log::internals::LogCheck;
use serde::{Deserialize, Serialize};

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Sample;

impl VitalsSample for Sample {
    const MESSAGE: &'static str = "a test's vitals";
}

const fn at(ms: u64) -> Instant {
    Instant::from_millis(ms)
}

#[test]
fn a_sample_takes_each_whole_second_and_the_period_each_of_its_seconds() {
    let period = VitalsPeriod::parse("3").unwrap();
    let mut sampler = VitalsSampler::<Sample>::new(period);
    // The first frame, at 0.2 s, starts the clock: the seconds end at 1.2, 2.2, 3.2...
    assert_eq!(sampler.due(at(200)), None);
    assert_eq!(sampler.due(at(1199)), None);
    assert_eq!(sampler.due(at(1200)), Some(SampleDue::Second));
    assert_eq!(sampler.due(at(1300)), None);
    assert_eq!(sampler.due(at(2250)), Some(SampleDue::Second));
    // The third second ends the period.
    assert_eq!(sampler.due(at(3200)), Some(SampleDue::SecondAndPeriod));
    // A stall from 3.2 s to 6.5 s takes one sample, and the next second ends at 7.2.
    assert_eq!(sampler.due(at(6500)), Some(SampleDue::Second));
    assert_eq!(sampler.due(at(7100)), None);
    assert_eq!(sampler.due(at(7200)), Some(SampleDue::Second));
    assert_eq!(sampler.due(at(8200)), Some(SampleDue::SecondAndPeriod));
    assert_eq!(
        VitalsPeriod::parse("1").unwrap().seconds(),
        NonZeroU32::new(1).unwrap()
    );
}

/// An exit asked at 1.6 s, a second into a period of three, logs that second's period at once,
/// and after it the sampler takes nothing, not even the seconds that end at 2.2 and 9.2.
#[test]
fn an_exit_takes_the_period_so_far_and_then_nothing() {
    let mut app = App::new();
    app.add_message::<AppExit>();
    VitalsSampler::<Sample>::new(VitalsPeriod::parse("3").unwrap()).install(&mut app);
    let mut sampler = app.world_mut().resource_mut::<VitalsSampler<Sample>>();
    assert_eq!(sampler.due(at(200)), None);
    assert_eq!(sampler.due(at(1200)), Some(SampleDue::Second));
    // No exit asked: the frame's sample waits for the next second.
    app.update();
    let mut sampler = app.world_mut().resource_mut::<VitalsSampler<Sample>>();
    assert_eq!(sampler.due(at(1500)), None);
    app.world_mut().write_message(AppExit::Success);
    app.update();
    let mut sampler = app.world_mut().resource_mut::<VitalsSampler<Sample>>();
    assert_eq!(sampler.due(at(1600)), Some(SampleDue::SecondAndPeriod));
    assert_eq!(sampler.due(at(2200)), None);
    assert_eq!(sampler.due(at(9200)), None);
    // A second exit asked takes no second sample.
    app.world_mut().write_message(AppExit::Success);
    app.update();
    let mut sampler = app.world_mut().resource_mut::<VitalsSampler<Sample>>();
    assert_eq!(sampler.due(at(9300)), None);
}

#[test]
fn an_app_without_the_process_samples_none_of_it() {
    let mut sampler = VitalsSampler::<Sample>::new(VitalsPeriod::DEFAULT);
    assert_eq!(sampler.process(SampleWindow::Second), None);
    let mut windows = Vec::new();
    let mut take = |_: &mut Sample, window, process| {
        assert_eq!(process, None);
        windows.push(window);
    };
    // A period of one second: each sample takes the second's, then the period's.
    let mut sampler = VitalsSampler::<Sample>::new(VitalsPeriod::parse("1").unwrap());
    sampler.sample(at(0), &mut take);
    sampler.sample(at(1000), &mut take);
    sampler.sample(at(2000), &mut take);
    assert_eq!(
        windows,
        [
            SampleWindow::Second,
            SampleWindow::Period,
            SampleWindow::Second,
            SampleWindow::Period
        ]
    );
    assert_eq!(sampler.ring().len(), 2);
}

/// A process whose counts the OS gives `reads` times, then refuses: each read raises its resident
/// bytes by a page, and a section counts one allocation a second and two a period.
#[derive(Debug)]
struct FixedProcess {
    reads: u32,
    read: u32,
}

impl FixedProcess {
    fn held(reads: u32) -> Box<dyn ProcessReader> {
        Box::new(Self { reads, read: 0 })
    }
}

impl ProcessReader for FixedProcess {
    fn read(&mut self) -> io::Result<()> {
        if self.read == self.reads {
            return Err(io::Error::other("refused"));
        }
        self.read += 1;
        Ok(())
    }

    fn take(&mut self, window: SampleWindow) -> ProcessSection {
        ProcessSection {
            heap_live_bytes: 0,
            allocations: match window {
                SampleWindow::Second => 1,
                SampleWindow::Period => 2,
            },
            frees: 0,
            bytes_allocated: 0,
            warnings: 0,
            errors: 0,
            log_lines_lost: 0,
            resident_bytes: 4096 * u64::from(self.read),
            user_time_ns: 0,
            system_time_ns: 0,
            minor_faults: None,
            major_faults: None,
            voluntary_switches: None,
            involuntary_switches: None,
            storage_read_bytes: None,
            storage_written_bytes: None,
        }
    }
}

#[test]
fn a_held_process_gives_each_window_its_section_until_the_os_refuses_it() {
    let log = LogCheck::start();
    let mut sampler = VitalsSampler::<Sample>::new(VitalsPeriod::DEFAULT);
    sampler.hold(FixedProcess::held(2));
    // The second's reads the OS, and the period's, which takes it after, reads the same reading:
    // one page after the first read, two after the second.
    let sections = |sampler: &mut VitalsSampler<Sample>| {
        let second = sampler.process(SampleWindow::Second).unwrap();
        let period = sampler.process(SampleWindow::Period).unwrap();
        [
            (second.resident_bytes, second.allocations),
            (period.resident_bytes, period.allocations),
        ]
    };
    assert_eq!(sections(&mut sampler), [(4096, 1), (4096, 2)]);
    assert_eq!(sections(&mut sampler), [(8192, 1), (8192, 2)]);
    assert_eq!(log.take::<ProcessVitalsLost>(), []);
    // The third read is refused: logged once, and the sampler holds the process no more.
    assert_eq!(sampler.process(SampleWindow::Second), None);
    assert_eq!(sampler.process(SampleWindow::Period), None);
    assert_eq!(sampler.process(SampleWindow::Second), None);
    assert_eq!(
        log.take::<ProcessVitalsLost>(),
        [ProcessVitalsLost {
            error: "refused".to_owned()
        }]
    );
}

#[test]
#[should_panic(expected = "an app holds the process's vitals once")]
fn an_app_holds_the_process_once() {
    let mut sampler = VitalsSampler::<Sample>::new(VitalsPeriod::DEFAULT);
    sampler.hold(FixedProcess::held(1));
    sampler.hold(FixedProcess::held(1));
}
