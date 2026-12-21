use super::*;

const CARRY: ShakeCarry = ShakeCarry {
    range: 150.0,
    most: 10.0,
    keep: 0.75,
    still: 0.01,
};

#[test]
fn a_shake_falls_off_with_distance_keeps_its_share_each_step_turns_and_stills() {
    let mut shake = ViewShake::new(Some(CARRY), 7);
    // A still view stays still.
    shake.step();
    assert_eq!(shake.offset(), Vec2::ZERO);
    // A shake of 5 at 75 of 150 from the pivot adds 5 × (1 − 1/2) = 2.5.
    shake.add(5.0, Vec2::new(75.0, 0.0), Vec2::ZERO);
    let way = shake.way;
    assert!((way.length() - 1.0).abs() < 1e-6);
    shake.step();
    assert_eq!(shake.offset(), way * 2.5);
    // Then 2.5 × 0.75 = 1.875, the other way.
    shake.step();
    assert_eq!(shake.offset(), -way * 1.875);
    shake.step();
    assert_eq!(shake.offset(), way * 1.40625);
    // 2.5 × 0.75ⁿ stays above 0.01 while n ≤ 19: the 20th step offsets by 0.0105…, and the
    // 21st, of 0.0079…, stills.
    for _ in 3..20 {
        shake.step();
    }
    assert_ne!(shake.offset(), Vec2::ZERO);
    shake.step();
    assert_eq!(shake.offset(), Vec2::ZERO);
    assert_eq!(shake.strength, 0.0);
}

#[test]
fn a_shake_past_the_range_adds_nothing_and_the_strength_stops_at_the_most() {
    let mut shake = ViewShake::new(Some(CARRY), 7);
    // At 151 of 150 a shake adds nothing, but draws its way, as the game's does.
    shake.add(10.0, Vec2::new(0.0, 151.0), Vec2::ZERO);
    assert_eq!(shake.strength, 0.0);
    let first = shake.way;
    shake.add(10.0, Vec2::new(0.0, 151.0), Vec2::ZERO);
    assert_ne!(shake.way, first);
    // At the pivot, 7.5 and 7.5 add to 15, held at the most, 10, not set to the game's 3.
    shake.add(7.5, Vec2::new(4.0, 3.0), Vec2::new(4.0, 3.0));
    assert_eq!(shake.strength, 7.5);
    shake.add(7.5, Vec2::new(4.0, 3.0), Vec2::new(4.0, 3.0));
    assert_eq!(shake.strength, 10.0);
    // The pivot matters: from a pivot 150 away the same shake adds nothing.
    let mut far = ViewShake::new(Some(CARRY), 7);
    far.add(7.5, Vec2::new(4.0, 3.0), Vec2::new(4.0, 153.0));
    assert_eq!(far.strength, 0.0);
    // A view of no carry, of a file whose effects shake nothing, shakes never.
    let mut none = ViewShake::new(None, 7);
    none.add(7.5, Vec2::new(4.0, 3.0), Vec2::new(4.0, 3.0));
    none.step();
    assert_eq!((none.strength, none.offset()), (0.0, Vec2::ZERO));
}
