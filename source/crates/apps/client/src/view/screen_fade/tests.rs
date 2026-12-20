use campfire_math::{Num, Rounding};

use super::*;

#[test]
fn a_fade_shows_from_the_tick_the_client_first_held_it() {
    // The rain's lightning, 0.6 to 0 over a rise of 1, a hold of 2 and a fall of 2, which the
    // server set in tick 10 and the client first held at its tick 14: it shows 0.6 at 14, then
    // steps a level a tick, 0.2 at 18, and none from 20; none before 14.
    let six = Num::from_bits(Num::ONE.to_bits() * 3 / 5);
    let fade = MatchFade {
        blend: FadeBlend::Add,
        from: six,
        to: Num::ZERO,
        rise: 1,
        hold: 2,
        fall: 2,
        start: Tick::new(10),
    };
    let look = |now| FadeLook::of(&fade, Tick::new(14), Tick::new(now)).map(|look| look.level);
    let third = six
        .checked_mul_div_int(1, 3, Rounding::NearestEven)
        .unwrap();
    assert_eq!(look(13), None);
    assert_eq!(look(14), Some(six.float()));
    assert_eq!(look(15), Some(0.0));
    assert_eq!(look(18), Some(third.float()));
    assert_eq!(look(20), None);
    assert_eq!(
        FadeLook::of(&fade, Tick::new(14), Tick::new(14))
            .unwrap()
            .blend,
        FadeBlend::Add
    );
}

#[test]
fn a_fade_a_late_joiner_first_holds_steps_from_the_servers_tick() {
    // A fade set in tick 10 that rises over 2 ticks to 1, holds it 100 and falls over 2, which a
    // client holds with a second's window of 30 ticks. First held as it joins at tick 40, 30 ticks
    // on, it steps from the tick it holds it, as one of the last second plays whole; at tick 41,
    // 31 on, from tick 10, so it shows the hold's 1 there through tick 112, the fall's level of the
    // server's tick 114 there, and none from tick 115, past its fall.
    // A fade that only changed, which the client already held, steps from the tick it holds it
    // however late it comes.
    let fade = MatchFade {
        blend: FadeBlend::Multiply,
        from: Num::ZERO,
        to: Num::ONE,
        rise: 2,
        hold: 100,
        fall: 2,
        start: Tick::new(10),
    };
    let back = Ticks::new(30);
    let begun = |joined, now| ShownFade::begun(&fade, joined, Tick::new(now), back);
    assert_eq!(begun(true, 40), Tick::new(40));
    assert_eq!(begun(true, 41), Tick::new(10));
    assert_eq!(begun(false, 41), Tick::new(41));
    assert_eq!(begun(true, 5), Tick::new(5));
    let look = |now| FadeLook::of(&fade, begun(true, 41), Tick::new(now)).map(|look| look.level);
    assert_eq!(look(41), Some(1.0));
    assert_eq!(look(112), Some(1.0));
    let falling = fade.level(Tick::new(114)).map(FloatNum::float);
    assert_eq!(look(114), falling);
    assert_ne!(falling, Some(1.0));
    assert_eq!(look(115), None);
}
