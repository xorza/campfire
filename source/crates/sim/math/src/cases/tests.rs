use super::*;

#[test]
fn a_draw_is_splitmix64_and_keeps_to_its_range() {
    // SplitMix64's first two words from 0.
    let mut draw = Draw::new(0);
    assert_eq!(draw.next(), 0xe220_a839_7b1d_cdaf);
    assert_eq!(draw.next(), 0x6e78_9e6a_a1b9_65f4);
    // Two streams of one seed draw alike, and their draws differ from each other.
    let three = || {
        let mut draw = Draw::new(Cases::SEED);
        [draw.value::<u64>(), draw.value(), draw.value()]
    };
    let first = three();
    assert_eq!(three(), first);
    assert_ne!(first[0], first[1]);
    // Each bound of a range holds, each value of a small one comes, and the ends of a whole type.
    let mut draw = Draw::new(1);
    let mut seen = [false; 7];
    for _ in 0..1000 {
        let value = draw.range(-3_i64..=3);
        seen[usize::try_from(value + 3).unwrap()] = true;
        assert!((5..6).contains(&draw.range(5_u32..6)));
        assert!(draw.range(10_u64..) >= 10);
        assert!(draw.range(..-1_i128) < -1);
        assert!(draw.pick(3) < 3);
    }
    assert_eq!(seen, [true; 7]);
    assert_eq!(draw.range(i64::MAX..=i64::MAX), i64::MAX);
    assert_eq!(draw.range(i128::MIN..=i128::MIN), i128::MIN);
    for value in [i64::MIN, -1, 0, i64::MAX] {
        assert_eq!(i64::of_offset(value.offset()), value);
    }
    for value in [i128::MIN, -1, 0, i128::MAX] {
        assert_eq!(i128::of_offset(value.offset()), value);
    }
    assert_eq!(
        (i64::MIN.offset(), i64::MAX.offset()),
        (0, u128::from(u64::MAX))
    );
    assert_eq!((i128::MIN.offset(), i128::MAX.offset()), (0, u128::MAX));
    // A case's inputs are what it drew, each written as it came.
    let mut draw = Draw::new(2);
    let (a, b) = (draw.range(0_u8..=9), draw.value::<bool>());
    assert_eq!(draw.drawn, format!("{a:?} {b:?} "));
}

#[test]
fn each_case_runs_once_on_one_stream() {
    let mut cases = 0_u32;
    let mut words = Vec::new();
    Cases::check(|draw| {
        cases += 1;
        if words.len() < 2 {
            words.push(draw.value::<u64>());
        }
    });
    assert_eq!(cases, Cases::COUNT);
    let mut draw = Draw::new(Cases::SEED);
    assert_eq!(words, [draw.value::<u64>(), draw.value()]);
}
