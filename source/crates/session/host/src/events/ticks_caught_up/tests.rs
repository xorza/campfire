use campfire_log::internals::round_trip;

use super::*;

#[test]
fn a_frame_of_several_ticks_is_its_first_and_last_tick() {
    let tick = Tick::new;
    // A frame that started with tick 50 next and ended with 56 ran 50 to 55; one that
    // ended with 52 ran 50 and 51; one that ended with 51 or 50 ran one tick or none.
    let caught_up = TicksCaughtUp::of(tick(50), tick(56)).unwrap();
    assert_eq!(
        caught_up,
        TicksCaughtUp {
            first: tick(50),
            last: tick(55)
        }
    );
    assert_eq!(
        TicksCaughtUp::of(tick(50), tick(52)),
        Some(TicksCaughtUp {
            first: tick(50),
            last: tick(51)
        })
    );
    assert_eq!(TicksCaughtUp::of(tick(50), tick(51)), None);
    assert_eq!(TicksCaughtUp::of(tick(50), tick(50)), None);
    round_trip(&caught_up);
}
