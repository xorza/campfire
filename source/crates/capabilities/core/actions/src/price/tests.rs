use campfire_math::Rounding;
use campfire_values::ResourceId;

use super::*;

#[test]
fn a_price_scales_each_amount_rounded_down_and_never_below_nothing() {
    let gold = |amount| ResourceAmount {
        resource: ResourceId::new(0),
        amount,
    };
    let tenth = Num::ONE.checked_div_int(10, Rounding::NearestEven).unwrap();
    // 10 % off 1001 is 900.9, down to 900; the whole is 1001; twice the cost less 200 %, none.
    assert_eq!(Price::of_share(-tenth).of(gold(1001)), gold(900));
    // A tenth is 1677722 / 2^24, so 90 % is 15099494 / 2^24, and 800 of it 720 less 320 / 2^24:
    // within 800 halves of a bit of 720, so 720; 25 of it is 22.4999994, down to 22.
    let ninety = Price::of_share(-tenth);
    assert_eq!(ninety.0.to_bits(), 15_099_494);
    assert_eq!(ninety.of(gold(800)), gold(720));
    assert_eq!(ninety.of(gold(25)), gold(22));
    // A scale one bit short of 1 is short twice its error: 2^23 of it is 2^23 less a half,
    // past the quarter its error makes, so it stays below.
    let short = Price::of_share(Num::from_bits(-1));
    assert_eq!(short.of(gold(1 << 23)), gold((1 << 23) - 1));
    assert_eq!(Price::of_share(-Num::HALF).of(gold(1)), gold(0));
    assert_eq!(Price::FULL.of(gold(1001)), gold(1001));
    assert_eq!(Price::of_share(Num::int(-3)).of(gold(1001)), gold(0));
    // Half again of the most an amount holds stops there, as does the most a scale holds; a
    // scale of none makes none of it, a whole product however large its error.
    assert_eq!(
        Price::of_share(Num::HALF).of(gold(i64::MAX)),
        gold(i64::MAX)
    );
    assert_eq!(Price::of_share(Num::MAX).of(gold(i64::MAX)), gold(i64::MAX));
    assert_eq!(Price::of_share(-Num::ONE).of(gold(i64::MAX)), gold(0));
    let mut paid = vec![gold(7)];
    Price::of_share(Num::ONE).of_all(&[gold(3), gold(5)], &mut paid);
    assert_eq!(paid, [gold(6), gold(10)]);
}

#[test]
fn a_payment_of_its_costs_resources_in_their_order_of_no_amount_below_0_is_priced() {
    let of = |resource, amount| ResourceAmount {
        resource: ResourceId::new(resource),
        amount,
    };
    let cost = [of(0, 100), of(1, 50)];
    let priced = |paid: &[ResourceAmount]| ResourceAmount::priced(&cost, paid);
    assert!(priced(&[of(0, 90), of(1, 45)]));
    assert!(priced(&[of(0, 0), of(1, 200)]));
    assert!(!priced(&[of(1, 45), of(0, 90)]));
    assert!(!priced(&[of(0, 90)]));
    assert!(!priced(&[of(0, 90), of(1, 45), of(2, 1)]));
    assert!(!priced(&[of(0, 90), of(1, -1)]));
    assert!(ResourceAmount::priced(&[], &[]));
}
