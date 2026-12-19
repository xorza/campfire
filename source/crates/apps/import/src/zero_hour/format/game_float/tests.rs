use super::*;

#[test]
fn a_float_converts_exactly_or_rounds_once_below_a_step() {
    let num = |value: f32| to_num(value).map(Num::to_bits);
    // A float of sign `negative`, exponent `power` and fraction `fraction`, by its bits.
    let float = |negative: bool, power: i32, fraction: u32| {
        let exponent = u32::try_from(power + 127).unwrap();
        f32::from_bits((u32::from(negative) << 31) | (exponent << 23) | fraction)
    };
    // 1234.5677 in `f32` is 1234.5677490234375, 20,712,609,792 steps of 2⁻²⁴; −0.625,
    // 1.25 · 2⁻¹ below 0, is 10,485,760 steps below.
    assert_eq!(num(1234.5677), Ok(20_712_609_792));
    assert_eq!(num(float(true, -1, 0x20_0000)), Ok(-10_485_760));
    // 2⁻²⁵ is half a step and rounds to the even 0; 1.5 · 2⁻²⁴ rounds to the even 2;
    // 1.25 · 2⁻²⁴ to 1; −1.5 · 2⁻²⁴ to −2.
    assert_eq!(num(float(false, -25, 0)), Ok(0));
    assert_eq!(num(float(false, -24, 0x40_0000)), Ok(2));
    assert_eq!(num(float(false, -24, 0x20_0000)), Ok(1));
    assert_eq!(num(float(true, -24, 0x40_0000)), Ok(-2));
    // The smallest normal float, the smallest subnormal, and −0 are 0.
    assert_eq!(num(f32::MIN_POSITIVE), Ok(0));
    assert_eq!(num(f32::from_bits(1)), Ok(0));
    assert_eq!(num(f32::from_bits(1 << 31)), Ok(0));
    // (2²⁴ − 1) · 2¹⁵, the largest float below 2³⁹, is 2⁶³ − 2³⁹ steps; 2³⁹ is past a `Num`,
    // and −2³⁹, its least, is not.
    assert_eq!(
        num(float(false, 38, 0x7F_FFFF)),
        Ok(i64::MAX - (1 << 39) + 1)
    );
    assert_eq!(num(float(false, 39, 0)), Err(FloatError::OutOfRange));
    assert_eq!(num(float(true, 39, 0)), Ok(i64::MIN));
    assert_eq!(num(1e12), Err(FloatError::OutOfRange));
    assert_eq!(num(f32::MAX), Err(FloatError::OutOfRange));
    assert_eq!(num(f32::NAN), Err(FloatError::NotFinite));
    assert_eq!(num(f32::NEG_INFINITY), Err(FloatError::NotFinite));
}

#[test]
fn a_bonus_adds_its_factor_less_1_in_the_games_float() {
    // 1.2 in `f32` is 1.2000000476837158, so 0.20000004768371582 more, 3355444 steps of 2⁻²⁴
    // within the step the subtraction rounds nothing of; 1 adds none.
    assert_eq!(less_one(1.2), Ok(Some(Num::from_bits(3_355_444))));
    assert_eq!(less_one(0.5), Ok(Some(-Num::HALF)));
    assert_eq!(less_one(1.0), Ok(None));
    assert_eq!(less_one(f32::INFINITY), Err(FloatError::NotFinite));
}

#[test]
fn a_float_share_is_its_nearest_billionth_from_0_to_1() {
    let parts = |value: f32| to_share(value).map(Share::parts);
    // 0.8 in `f32` is 0.800000011920929, 800,000,011.92 billionths: 800,000,012; 0.1 is
    // 0.100000001490116, 100,000,001. 0, 1 and 0.5 are exact; below 0, past 1 by a millionth and
    // not a number are none.
    assert_eq!(parts(0.8), Some(800_000_012));
    assert_eq!(parts(0.1), Some(100_000_001));
    assert_eq!(parts(1.000_001), None);
    assert_eq!(
        [parts(0.0), parts(1.0), parts(0.5)],
        [Some(0), Some(1_000_000_000), Some(500_000_000)]
    );
    assert_eq!(
        [parts(-0.1), parts(1.01), parts(f32::NAN)],
        [None, None, None]
    );
}

#[test]
fn a_written_share_is_the_shortest_decimal_of_its_float() {
    let parts = |value: f32| to_written_share(value).map(Share::parts);
    // 5 / 100 in `f32` is 0.0500000007450580596923828125, whose nearest billionth is
    // 50,000,001, and whose shortest decimal is 0.05, 50,000,000; 1 / 3 writes 0.33333334.
    assert_eq!(to_share(5.0 / 100.0).map(Share::parts), Some(50_000_001));
    assert_eq!(parts(5.0 / 100.0), Some(50_000_000));
    assert_eq!(parts(20.0 / 100.0), Some(200_000_000));
    assert_eq!(parts(1.0 / 3.0), Some(333_333_340));
    assert_eq!([parts(0.0), parts(1.0)], [Some(0), Some(1_000_000_000)]);
    // Below 0, past 1, of more than nine digits, and not a number are none.
    assert_eq!(
        [parts(-0.05), parts(1.5), parts(1e-10), parts(f32::NAN)],
        [None, None, None, None]
    );
}
