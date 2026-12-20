use super::*;

#[test]
fn a_pace_holds_what_it_was_set_to_and_each_speed_scales_the_rate() {
    let pace = Pace::default();
    assert_eq!((pace.is_paused(), pace.speed()), (false, PaceSpeed::Normal));
    pace.set_paused(true);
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

/// The pace's rate is its speed's until the server measured one, then the lesser of the two:
/// at 21 Hz, a server that sustains 100 Hz caps the fastest speed's 336 Hz and leaves the
/// quadruple speed's 84 Hz, and one that sustains 10 Hz caps half speed's 10.5 Hz too.
#[test]
fn a_paces_rate_is_its_speeds_at_most_what_its_server_sustains() {
    let rate = |ticks, seconds| {
        TickRate::new(
            NonZeroU32::new(ticks).unwrap(),
            NonZeroU32::new(seconds).unwrap(),
        )
    };
    let session = rate(21, 1);
    let pace = Pace::default();
    pace.set_speed(PaceSpeed::Fastest);
    assert_eq!(pace.rate(session), rate(336, 1));
    pace.sustain(NonZeroU32::new(100).unwrap());
    let rates = PaceSpeed::ALL.map(|speed| {
        pace.set_speed(speed);
        pace.rate(session)
    });
    assert_eq!(
        rates,
        [
            rate(21, 2),
            rate(21, 1),
            rate(42, 1),
            rate(84, 1),
            rate(100, 1)
        ]
    );
    pace.sustain(NonZeroU32::new(10).unwrap());
    pace.set_speed(PaceSpeed::Half);
    assert_eq!(pace.rate(session), rate(10, 1));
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
