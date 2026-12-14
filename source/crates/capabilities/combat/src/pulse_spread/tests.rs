use super::*;

#[test]
fn its_shots_part_its_ticks_and_end_at_its_count() {
    // The Laser Cannon's 60 shots over 510 ticks fall every 8.5: 0, 8, 17, 25, ..., the last,
    // 59, at ⌊59 × 510 / 60⌋ = ⌊501.5⌋ = 501 ticks; the 60th is none. The Particle Cannon's
    // 40 over 360 fall every 9, the last at 351. A span of 0 fires each at its first shot.
    let start = Tick::new(100);
    let spread = |count, over| PulseSpread {
        count: NonZeroU16::new(count).unwrap(),
        over: Ticks::new(over),
    };
    let laser = spread(60, 510);
    let at = |shot| laser.at(start, shot).map(Tick::get);
    assert_eq!([0, 1, 2, 3].map(at), [100, 108, 117, 125].map(Some));
    assert_eq!(at(59), Some(601));
    assert_eq!(at(60), None);
    assert_eq!(at(u16::MAX), None);
    let particle = spread(40, 360);
    assert_eq!(particle.at(start, 39), Some(Tick::new(451)));
    assert_eq!(particle.at(start, 40), None);
    assert_eq!(spread(3, 0).at(start, 2), Some(start));
    // A span at the limit shares without overflow.
    let far = spread(u16::MAX, Ticks::LIMIT.get());
    let last = far.at(Tick::ZERO, u16::MAX - 1).unwrap().get();
    assert_eq!(
        u128::from(last),
        (u128::from(u16::MAX) - 1) * (1 << 62) / u128::from(u16::MAX)
    );
}
