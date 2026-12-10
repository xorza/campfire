use campfire_codec::Binary;

use super::*;

#[test]
fn a_meter_holds_0_to_its_positive_max() {
    assert_eq!(Meter::new(Num::ZERO), None);
    assert_eq!(Meter::new(-Num::EPSILON), None);
    let mut meter = Meter::new(Num::int(10)).unwrap();
    assert_eq!((meter.current(), meter.max()), (Num::int(10), Num::int(10)));
    // 4 of 10 leaves 6, all 4 taken; 7 of 6 takes the 6 left.
    assert_eq!(meter.take(Num::int(4)), Num::int(4));
    assert_eq!(meter.current(), Num::int(6));
    assert_eq!(meter.take(Num::int(7)), Num::int(6));
    assert!(meter.is_empty());
    // Adding 3 to 0 of 10 gives 3; 9 more stops at 10; the most a number holds, at 10 too.
    for (added, current) in [
        (Num::int(3), Num::int(3)),
        (Num::int(9), Num::int(10)),
        (Num::MAX, Num::int(10)),
    ] {
        meter.add(added);
        assert_eq!(meter.current(), current);
    }
    // Either takes an amount of either sign within 0 and 10. From 5: adding -3 leaves 2, and
    // -9 more leaves 0; from 5 again, taking -3 adds 3, to 8, taking -9 adds the 2 left to
    // 10, and taking the least number, a difference past the largest, leaves 10.
    meter.take(Num::int(5));
    for (added, current) in [(-3, 2), (-9, 0)] {
        meter.add(Num::int(added));
        assert_eq!(meter.current(), Num::int(current));
    }
    meter.add(Num::int(5));
    for (taken, took, current) in [
        (Num::int(-3), Num::int(-3), 8),
        (Num::int(-9), Num::int(-2), 10),
        (Num::MIN, Num::ZERO, 10),
    ] {
        assert_eq!(meter.take(taken), took);
        assert_eq!(meter.current(), Num::int(current));
    }
    meter.take(Num::int(10));
    // A rise of 5 to 15 raises 0 to 5; a fall to 3 cuts it to 3; a rise to 20 raises it by
    // 17, to 20; a fall to 12 cuts it to 12.
    for (max, current) in [(15, 5), (3, 3), (20, 20), (12, 12)] {
        meter.set_max(Num::int(max));
        assert_eq!(
            (meter.current(), meter.max()),
            (Num::int(current), Num::int(max))
        );
    }

    // 1 a second at 3 ticks a second, from 2 of 12: 2²⁴ bits ÷ 3 is 5 592 405, a third of a
    // bit left; the third tick carries two thirds, 1 more: 2²⁴ in all, exactly 1.
    meter.take(Num::int(10));
    for gain in [5_592_405, 5_592_405, 5_592_406] {
        let before = meter.current();
        meter.regen(Num::ONE, 3);
        assert_eq!(meter.current() - before, Num::from_bits(gain));
    }
    assert_eq!(meter.current(), Num::int(3));
    // Full, or empty, it drops the remainder.
    meter.set_max(Num::int(3));
    meter.regen(Num::ONE, 3);
    assert_eq!((meter.current(), meter.carry), (Num::int(3), 0));
    meter.regen(-Num::int(9), 3);
    assert_eq!((meter.current(), meter.carry), (Num::ZERO, 0));
    // A take to empty and a fill drop it too: 1 a second from 2 of 12 carries a third of a
    // bit, which neither end keeps.
    let carrying = |meter: &mut Meter| {
        meter.set_max(Num::int(12));
        meter.take(Num::int(12));
        meter.add(Num::int(2));
        meter.regen(Num::ONE, 3);
        assert_eq!(meter.carry, 1);
    };
    carrying(&mut meter);
    meter.take(Num::int(12));
    assert_eq!(meter.carry, 0);
    carrying(&mut meter);
    meter.fill();
    assert_eq!(meter.carry, 0);
    // What a restored meter carries is settled at 3 ticks a second below 3 parts, and only
    // between its ends.
    let meter = |current, carry| Meter {
        current: Num::int(current),
        max: Num::int(10),
        carry,
    };
    assert!(meter(5, 2).is_settled(3) && meter(0, 0).is_settled(3) && meter(10, 0).is_settled(3));
    assert!(
        !meter(5, 3).is_settled(3) && !meter(0, 1).is_settled(3) && !meter(10, 1).is_settled(3)
    );

    for (current, max, reads) in [
        (0, 10, true),
        (10, 10, true),
        (11, 10, false),
        (-1, 10, false),
        (0, 0, false),
    ] {
        let encoded = Binary::encode(&(Num::int(current), Num::int(max), 0_u32));
        let decoded = Binary::decode::<Meter>(&encoded);
        assert_eq!(decoded.is_ok(), reads, "{current} of {max}");
    }
}
#[test]
#[should_panic(expected = "a meter's maximum is positive")]
fn a_meter_takes_no_maximum_of_none() {
    Meter::new(Num::ONE).unwrap().set_max(Num::ZERO);
}
