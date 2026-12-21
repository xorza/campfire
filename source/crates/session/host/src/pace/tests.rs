use super::*;

#[test]
fn a_pace_holds_what_it_was_set_to_and_each_speed_scales_the_rate() {
    let pace = Pace::default();
    assert_eq!((pace.is_paused(), pace.speed()), (false, PaceSpeed::Normal));
    pace.set_paused(true);
    // Each speed is held by its own number, and read back as itself.
    assert_eq!(PaceSpeed::ALL.map(PaceSpeed::index), [0, 1, 2, 3, 4]);
    for speed in PaceSpeed::ALL {
        pace.set_speed(speed);
        assert_eq!(pace.speed(), speed);
    }
    assert!(pace.is_paused());
    // 21 Hz: 21 ticks every 2 s, 21, 42, 84 and 336 Hz.
    let rate = |ticks, seconds| {
        TickRate::new(
            NonZeroU32::new(ticks).unwrap(),
            NonZeroU32::new(seconds).unwrap(),
        )
    };
    assert_eq!(
        PaceSpeed::ALL.map(|speed| speed.rate(rate(21, 1))),
        [
            rate(21, 2),
            rate(21, 1),
            rate(42, 1),
            rate(84, 1),
            rate(336, 1)
        ]
    );
    // A run plays at the fastest speed, and its end pauses at the speed before it.
    pace.set_speed(PaceSpeed::Half);
    assert_eq!(pace.start_run(), PaceSpeed::Half);
    assert_eq!(
        (pace.is_paused(), pace.speed()),
        (false, PaceSpeed::Fastest)
    );
    pace.end_run(PaceSpeed::Half);
    assert_eq!((pace.is_paused(), pace.speed()), (true, PaceSpeed::Half));
}

#[test]
fn each_speed_is_the_consoles_speed_of_its_name_and_back() {
    let console = PaceSpeed::ALL.map(GameSpeed::from);
    assert_eq!(
        console,
        [
            GameSpeed::Half,
            GameSpeed::Normal,
            GameSpeed::Double,
            GameSpeed::Quadruple,
            GameSpeed::Fastest
        ]
    );
    assert_eq!(console.map(PaceSpeed::from), PaceSpeed::ALL);
}

#[test]
#[should_panic(expected = "a pace holds a speed's index, not 5")]
fn a_pace_holds_no_number_past_its_speeds() {
    PaceSpeed::of_index(5);
}
