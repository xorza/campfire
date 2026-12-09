use std::time::Duration;

use super::*;

#[test]
fn an_epoch_that_went_back_or_apart_from_the_clock_shows_a_gateway_that_lost_its_state() {
    let start = Instant::now();
    let at = |seconds, read_s| Epoch {
        seconds,
        read_at: start + Duration::from_secs(read_s),
    };
    // A gateway at 1,000 s; 160 s later by this host's clock it says `later`.
    let first = at(1000, 0);
    let lost = |later| {
        let later = at(later, 160);
        (later.pcp_lost_since(first), later.nat_pmp_lost_since(first))
    };
    // The same pace: 1,160 s.
    assert_eq!(lost(1160), (false, false));
    // It started again: 5 s.
    assert_eq!(lost(5), (true, true));
    // PCP takes a sixteenth and 2 s either way. Behind: 160 − 10 = 150 s of this host's are
    // within 2 s of its 148 s and past 2 s of its 147 s. Ahead: 173 s of its, less the 10 s of
    // their sixteenth, are 163 s, past this host's 160 + 2 s, and 172 s are 162 s, within.
    assert_eq!([lost(1148).0, lost(1147).0], [false, true]);
    assert_eq!([lost(1172).0, lost(1173).0], [false, true]);
    // NAT-PMP expects 1,000 + 160 × 7 / 8 = 1,140 s, and takes 2 s under it; a gateway ahead
    // of the clock lost nothing.
    assert_eq!([lost(1138).1, lost(1137).1], [false, true]);
    assert!(!lost(100_000).1);
    // A PCP time one second back is the gateway's rounding, and two a restart; read in the
    // same second, as an announcement sent twice is.
    let again = |seconds| at(seconds, 0).pcp_lost_since(first);
    assert_eq!([again(999), again(998)], [false, true]);
    assert!(!at(998, 0).nat_pmp_lost_since(first));
    assert!(at(997, 0).nat_pmp_lost_since(first));
}
