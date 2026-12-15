use super::*;

#[test]
fn a_value_falls_in_the_bucket_of_its_highest_bits() {
    // Under 16, each value is its own bucket: 0..8 by value, then e = 3 with width 1.
    for value in 0..16 {
        assert_eq!(bucket(value), value as usize);
        assert_eq!(upper_bound(value as usize), value);
    }
    // 16 = 0b10000: e = 4, sub = 16 >> 1 & 7 = 0, bucket 8·2 + 0 = 16, which holds 16 and 17.
    assert_eq!(bucket(16), 16);
    assert_eq!(bucket(17), 16);
    assert_eq!(upper_bound(16), 17);
    assert_eq!(bucket(18), 17);
    // 1000 = 0b1111101000: e = 9, sub = 1000 >> 6 & 7 = 15 & 7 = 7, bucket 8·7 + 7 = 63, which
    // holds 15·64 = 960 to 1023.
    assert_eq!(bucket(1000), 63);
    assert_eq!(bucket(960), 63);
    assert_eq!(bucket(959), 62);
    assert_eq!(upper_bound(63), 1023);
    // Each power of two starts a bucket whose lower neighbour ends one below it.
    for highest in 3_usize..64 {
        let power = 1_u64 << highest;
        assert_eq!(bucket(power), 8 * (highest - 2));
        assert_eq!(upper_bound(bucket(power) - 1), power - 1);
    }
    // The last bucket ends at the largest `u64`.
    assert_eq!(bucket(u64::MAX), BUCKETS - 1);
    assert_eq!(upper_bound(BUCKETS - 1), u64::MAX);
}

#[test]
fn a_bucket_is_at_most_an_eighth_of_its_values_wide() {
    for index in 8..BUCKETS {
        let lower = upper_bound(index - 1) + 1;
        let width = upper_bound(index) - lower + 1;
        assert!(
            width.saturating_mul(8) <= lower,
            "bucket {index}: {lower} + {width}"
        );
    }
}

#[test]
fn quantiles_read_their_buckets_upper_bound_and_never_past_the_maximum() {
    let mut histogram = Histogram::new();
    // 100 records: 98 of 5, one of 1000 and one of 20.
    for _ in 0..98 {
        histogram.record(5);
    }
    histogram.record(1000);
    histogram.record(20);
    let summary = histogram.take(SampleWindow::Second).unwrap();
    // Rank ⌈100/2⌉ = 50 falls among the 98 fives, which bucket 5 holds exactly. Rank
    // ⌈100·99/100⌉ = 99 is the 20: e = 4, sub = 20 >> 1 & 7 = 2, a bucket of 20 and 21.
    assert_eq!(summary.median, 5);
    assert_eq!(summary.p99, 21);
    assert_eq!(summary.max, 1000);
    assert_eq!(summary.count.get(), 100);

    // One record of 1000: its bucket ends at 1023, which the maximum clamps to 1000.
    histogram.record(1000);
    let one = histogram.take(SampleWindow::Second).unwrap();
    assert_eq!((one.median, one.p99, one.max), (1000, 1000, 1000));

    // Two of 960 and 1000, of one bucket: the median's rank 1 reads the bucket's 1023, clamped.
    histogram.record(960);
    histogram.record(2000);
    let two = histogram.take(SampleWindow::Second).unwrap();
    // Rank ⌈2/2⌉ = 1 falls in 960's bucket, ending at 1023; rank ⌈2·99/100⌉ = 2 in 2000's,
    // 2000 = 0b11111010000: e = 10, sub = 2000 >> 7 & 7 = 7, ending at 2047, clamped to 2000.
    assert_eq!((two.median, two.p99, two.max), (1023, 2000, 2000));
}

#[test]
fn the_period_holds_every_second_it_took() {
    let mut histogram = Histogram::new();
    assert_eq!(histogram.take(SampleWindow::Second), None);
    histogram.record(3);
    assert_eq!(histogram.take(SampleWindow::Second).unwrap().max, 3);
    histogram.record(7);
    histogram.record(1);
    let second = histogram.take(SampleWindow::Second).unwrap();
    assert_eq!((second.count.get(), second.max), (2, 7));
    // The period took both seconds: 3, 7 and 1; median rank ⌈3/2⌉ = 2 is 3.
    let period = histogram.take(SampleWindow::Period).unwrap();
    assert_eq!((period.count.get(), period.median, period.max), (3, 3, 7));
    assert_eq!(histogram.take(SampleWindow::Period), None);
    assert_eq!(histogram.take(SampleWindow::Second), None);
}
