use super::*;

#[test]
fn each_window_takes_its_own_increase() {
    let mut counter = Counter::default();
    counter.add(3);
    assert_eq!(counter.take(SampleWindow::Second), 3);
    counter.add(4);
    // The second saw 3 before; the period saw nothing yet: 3 + 4.
    assert_eq!(counter.take(SampleWindow::Second), 4);
    assert_eq!(counter.take(SampleWindow::Period), 7);
    assert_eq!(counter.take(SampleWindow::Period), 0);
    assert_eq!(counter.total(), 7);
    counter.advance_to(10);
    assert_eq!(counter.take(SampleWindow::Second), 3);
}

#[test]
#[should_panic(expected = "a count only grows")]
fn a_total_that_falls_is_refused() {
    let mut counter = Counter::default();
    counter.advance_to(5);
    counter.advance_to(4);
}
