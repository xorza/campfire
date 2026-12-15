use campfire_log::internals::round_trip;

use super::*;

#[test]
fn the_event_reads_back_what_it_logs() {
    for bound in [
        Bound::LinkSend { link: 0 },
        Bound::LinkReceive { link: 3 },
        Bound::JournalBehind,
    ] {
        round_trip(&BoundNear {
            bound,
            peak: 900,
            limit: 1_000,
        });
    }
}

/// Three quarters of 1,000 is 750: a peak at it makes no event, and one past it does.
#[test]
fn a_peak_past_three_quarters_of_its_bound_makes_the_event() {
    let bound = Bound::LinkSend { link: 1 };
    let near = |peak| BoundNear::of(bound, PeakSummary { peak, bound: 1_000 });
    assert_eq!(near(750), None);
    assert_eq!(
        near(751),
        Some(BoundNear {
            bound,
            peak: 751,
            limit: 1_000
        })
    );
}
