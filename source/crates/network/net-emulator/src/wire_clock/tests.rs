use core::time::Duration;

use super::*;

/// A driven clock reads the instant it was last set to, zero before the first; the OS's
/// reads the time since it was made, which only grows.
#[test]
fn a_driven_clock_reads_what_it_was_set_to() {
    let mut clock = WireClock::new(TimeSource::Driven);
    assert_eq!(clock.now(), Instant::ZERO);
    let at = Instant::from_elapsed(Duration::from_millis(30));
    clock.set(at);
    assert_eq!(clock.now(), at);
    clock.set(at);
    assert_eq!(clock.now(), at);
    let os = WireClock::new(TimeSource::Os);
    let first = os.now();
    assert!(os.now() >= first);
}

#[test]
#[should_panic(expected = "only a driven wire clock is set")]
fn the_os_clock_is_not_set() {
    WireClock::new(TimeSource::Os).set(Instant::ZERO);
}
