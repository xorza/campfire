use super::*;

#[test]
fn a_window_holds_its_highest_and_starts_at_the_value_now() {
    let mut peak = Peak::new(100);
    peak.record(40);
    peak.record(90);
    peak.record(30);
    // The owner's value fell to 10 by the take.
    assert_eq!(
        peak.take(SampleWindow::Second, 10),
        PeakSummary {
            peak: 90,
            bound: 100
        }
    );
    // Nothing recorded since: the window held 10 throughout.
    assert_eq!(peak.take(SampleWindow::Second, 10).peak, 10);
    // A value its owner holds at the take that no record raised counts too.
    assert_eq!(peak.take(SampleWindow::Second, 20).peak, 20);
    // The period holds the seconds' peaks: max(90, 10, 20).
    assert_eq!(peak.take(SampleWindow::Period, 20).peak, 90);
    assert_eq!(peak.take(SampleWindow::Period, 5).peak, 20);
    // Each window starts again at the value at its take.
    assert_eq!(peak.take(SampleWindow::Second, 0).peak, 20);
    assert_eq!(peak.take(SampleWindow::Period, 0).peak, 20);
    assert_eq!(peak.take(SampleWindow::Period, 0).peak, 0);
}

#[test]
fn a_peak_is_near_its_bound_past_three_quarters() {
    // 3/4 of 100 is 75: at it is not past it.
    assert!(
        !PeakSummary {
            peak: 75,
            bound: 100
        }
        .is_near_bound()
    );
    assert!(
        PeakSummary {
            peak: 76,
            bound: 100
        }
        .is_near_bound()
    );
    assert!(
        PeakSummary {
            peak: u64::MAX,
            bound: u64::MAX
        }
        .is_near_bound()
    );
    assert!(!PeakSummary { peak: 0, bound: 0 }.is_near_bound());
}
