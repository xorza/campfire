use super::*;

const fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

#[test]
fn a_new_estimator_holds_no_estimate() {
    assert_eq!(RttEstimatorEwma::default().estimate(), None);
}

/// The first sample is the RTT, its half the deviation, and a quarter the jitter. Two more
/// equal samples keep the RTT and decay the deviation by 5/6 each: 50 ms · 5/6 / 2 =
/// 20.833_333 ms, then 50 ms · 25/36 / 2 = 17.361_111 ms. A reset drops the estimate.
#[test]
fn stable_samples_keep_the_rtt_and_decay_the_jitter() {
    let mut estimator = RttEstimatorEwma::default();
    let mut jitters = vec![];
    for _ in 0..3 {
        estimator.update_with_new_sample(ms(100));
        let estimate = estimator.estimate().unwrap();
        assert_eq!(estimate.rtt(), ms(100));
        jitters.push(estimate.jitter());
    }
    assert_eq!(
        jitters,
        [
            ms(25),
            Duration::from_nanos(20_833_333),
            Duration::from_nanos(17_361_111)
        ]
    );
    estimator.reset();
    assert_eq!(estimator.estimate(), None);
}

/// After three 100 ms samples the deviation is 50 ms · 25/36 = 34.722_222 ms, so a 1 s sample
/// clamps to 100 ms + 3 deviations = 204.166_667 ms, under the 300 ms and 600 ms caps and
/// over the 120 ms floor. The smoothed RTT moves 1/12 of the way to it: 108.680_556 ms, where
/// the raw sample would give 175 ms.
#[test]
fn an_outlier_clamps_to_three_deviations() {
    let mut estimator = RttEstimatorEwma::default();
    for _ in 0..3 {
        estimator.update_with_new_sample(ms(100));
    }
    estimator.update_with_new_sample(Duration::from_secs(1));
    assert_eq!(
        estimator.estimate().unwrap().rtt(),
        Duration::from_nanos(108_680_556)
    );
}

/// With no deviation, the floor of 6/5 of the smoothed RTT is the bound: after the RTT and
/// the deviation settle to 100 ms and 0, a 200 ms sample clamps to 120 ms, and the RTT moves
/// to 100 + 20/12 = 101.666_667 ms.
#[test]
fn a_zero_deviation_clamps_to_the_floor() {
    let mut estimator = RttEstimatorEwma {
        smoothed: Some(Smoothed {
            rtt: fine(ms(100)),
            deviation: 0,
        }),
        samples: 3,
    };
    estimator.update_with_new_sample(ms(200));
    assert_eq!(
        estimator.estimate().unwrap().rtt(),
        Duration::from_nanos(101_666_667)
    );
}

/// A lasting rise passes the clamp, which lets each sample rise to 6/5 of the smoothed RTT at
/// the least: from 100 ms with no deviation, samples of 200 ms clamp to 120 ms, then to
/// 6/5 · 101.666_667 = 122 ms, past the 3 deviations of 3.333_333 ms, so the RTT moves to
/// 101.666_667 + 20.333_333 / 12 = 103.361_111 ms, and the deviation to
/// 3.333_333 + (20.333_333 - 3.333_333) / 6 = 6.166_667 ms, half of it the jitter. It ends at the
/// samples' 200 ms with no jitter.
#[test]
fn a_lasting_rise_passes_the_clamp() {
    let mut estimator = RttEstimatorEwma {
        smoothed: Some(Smoothed {
            rtt: fine(ms(100)),
            deviation: 0,
        }),
        samples: 3,
    };
    estimator.update_with_new_sample(ms(200));
    estimator.update_with_new_sample(ms(200));
    assert_eq!(
        estimator.estimate(),
        Some(LinkEstimate::new(
            Duration::from_nanos(103_361_111),
            Duration::from_nanos(3_083_333)
        ))
    );
    for _ in 0..600 {
        estimator.update_with_new_sample(ms(200));
    }
    assert_eq!(
        estimator.estimate(),
        Some(LinkEstimate::new(ms(200), Duration::ZERO))
    );
}

/// A fall is not clamped: from 100 ms with no deviation, a sample of 40 ms moves the RTT by
/// 60 / 12 to 95 ms and the deviation to 60 / 6 = 10 ms, a jitter of 5 ms, and the samples' 40 ms
/// is where it ends, with no jitter.
#[test]
fn a_fall_is_followed_with_no_clamp() {
    let mut estimator = RttEstimatorEwma {
        smoothed: Some(Smoothed {
            rtt: fine(ms(100)),
            deviation: 0,
        }),
        samples: 3,
    };
    estimator.update_with_new_sample(ms(40));
    assert_eq!(estimator.estimate(), Some(LinkEstimate::new(ms(95), ms(5))));
    for _ in 0..600 {
        estimator.update_with_new_sample(ms(40));
    }
    assert_eq!(
        estimator.estimate(),
        Some(LinkEstimate::new(ms(40), Duration::ZERO))
    );
}
