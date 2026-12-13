use std::cmp::Ordering;
use std::collections::BTreeMap;

use campfire_codec::{Binary, Toml};

use super::*;
use crate::cases::{Cases, Draw};

pub(super) const ONE: i64 = 1 << 24;
pub(super) const HALF: i64 = 1 << 23;
pub(super) const QUARTER: i64 = 1 << 22;

pub(super) const fn n(bits: i64) -> Num {
    Num::from_bits(bits)
}

#[test]
fn int_conversion_is_exact_within_range() {
    assert_eq!(Num::ONE.to_bits(), 16_777_216);
    assert_eq!(Num::from_int(1), Some(Num::ONE));
    assert_eq!(Num::from_int(-3), Some(n(-50_331_648)));
    // 2³⁹ − 1 is the largest integer: (2³⁹ − 1) · 2²⁴ = 2⁶³ − 2²⁴.
    assert_eq!(Num::from_int((1 << 39) - 1), Some(n(i64::MAX - (ONE - 1))));
    assert_eq!(Num::from_int(-(1 << 39)), Some(Num::MIN));
    assert_eq!(Num::from_int(1 << 39), None);
    assert_eq!(Num::from_int(-(1 << 39) - 1), None);
}

#[test]
fn floor_ceil_round() {
    // (bits, floor, ceil, round); round sends halves away from zero.
    let cases = [
        (0, 0, 0, 0),
        (1, 0, 1, 0),
        (-1, -1, 0, 0),
        (HALF, 0, 1, 1),
        (-HALF, -1, 0, -1),
        (2 * ONE + HALF, 2, 3, 3),
        (-(2 * ONE + HALF), -3, -2, -3),
        (2 * ONE + HALF - 1, 2, 3, 2),
        (-(2 * ONE + HALF) + 1, -3, -2, -2),
        (i64::MAX, (1 << 39) - 1, 1 << 39, 1 << 39),
        (i64::MIN, -(1 << 39), -(1 << 39), -(1 << 39)),
        (-2 * ONE, -2, -2, -2),
    ];
    for (bits, floor, ceil, round) in cases {
        let x = n(bits);
        assert_eq!(
            (x.floor(), x.ceil(), x.round()),
            (floor, ceil, round),
            "bits {bits}"
        );
        // Exactly the whole numbers, whose floor is their ceiling, convert.
        assert_eq!(x.to_int(), (floor == ceil).then_some(floor), "bits {bits}");
    }
}

#[test]
fn add_sub_neg() {
    // 1.5 + 2.25 = 3.75; 1.5 − 2.25 = −0.75.
    assert_eq!(
        n(ONE + HALF) + n(2 * ONE + QUARTER),
        n(3 * ONE + HALF + QUARTER)
    );
    assert_eq!(n(ONE + HALF) - n(2 * ONE + QUARTER), n(-(HALF + QUARTER)));
    assert_eq!(-n(ONE), n(-ONE));
    assert_eq!(Num::MAX.checked_add(Num::EPSILON), None);
    assert_eq!(Num::MIN.checked_sub(Num::EPSILON), None);
    assert_eq!(Num::MIN.checked_neg(), None);
    assert_eq!(Num::MAX.checked_neg(), Some(n(-i64::MAX)));
    // Saturating, a sum past either end stops at it, and one within is exact.
    assert_eq!(Num::MAX.saturating_add(Num::EPSILON), Num::MAX);
    assert_eq!(Num::MIN.saturating_add(-Num::EPSILON), Num::MIN);
    // A distance from 0: of −3, 3; of `MAX`, itself, and of the number after `MIN`, `MAX`.
    assert_eq!(Num::int(-3).abs(), Num::int(3));
    assert_eq!(Num::MAX.abs(), Num::MAX);
    assert_eq!((Num::MIN + Num::EPSILON).abs(), Num::MAX);
    assert_eq!(
        n(ONE + HALF).saturating_add(n(2 * ONE + QUARTER)),
        n(3 * ONE + HALF + QUARTER)
    );
}

#[test]
fn mul_rounds_to_nearest_even() {
    // (a, b, a · b in bits). ε = 2⁻²⁴, so ε · 0.5 = 0.5ε ties to 0, 1.5ε ties to 2ε, 2.5ε to 2ε.
    let cases = [
        (ONE + HALF, 2 * ONE, 3 * ONE),
        (HALF, HALF, QUARTER),
        (-(ONE + HALF), 2 * ONE, -3 * ONE),
        (1, HALF, 0),
        (3, HALF, 2),
        (5, HALF, 2),
        (-1, HALF, 0),
        (-3, HALF, -2),
        (1, HALF + QUARTER, 1),
        (1, QUARTER, 0),
        (-1, HALF + QUARTER, -1),
    ];
    for (a, b, product) in cases {
        assert_eq!(n(a) * n(b), n(product), "{a} · {b}");
        assert_eq!(n(b) * n(a), n(product), "{b} · {a}");
    }
}

#[test]
fn a_decay_rounds_once_from_its_wide_power() {
    // (factor in bits, power, result in bits). ½²⁴ is the last bit, ½²⁵ a tie to 0; (¾)¹⁰ is
    // 944 784 bits exactly; (1 − 2⁻²⁴)^(2²⁴) is 6 171 992.66… bits, about 1/e, and (16 217 975
    // bits)⁹⁰, a friction of 1/30 a tick over 3 s, 793 643.85… bits, each rounded once.
    let cases = [
        (HALF, 24, 1),
        (HALF, 25, 0),
        (HALF + QUARTER, 10, 944_784),
        (ONE - 1, 1 << 24, 6_171_993),
        (16_217_975, 90, 793_644),
        (ONE, 1 << 30, ONE),
        (0, 0, ONE),
        (0, 3, 0),
        (HALF, 0, ONE),
    ];
    for (factor, exp, power) in cases {
        assert_eq!(n(factor).fraction_pow(exp), n(power), "{factor} ^ {exp}");
    }
}

#[test]
fn a_product_of_three_rounds_once() {
    // The bits 17 117 393, 1 978 348 and 8 312 022: their product over 2⁴⁸ is 1 000 016.58…, so
    // rounds up to 1 000 017; the product of two rounded first, 2 018 461.24… to 2 018 461, then
    // times the third over 2²⁴, 1 000 016.46…, gives 1 000 016.
    let [a, b, c] = [17_117_393, 1_978_348, 8_312_022].map(Num::from_bits);
    let nearest = Rounding::NearestEven;
    assert_eq!(
        a.checked_mul_mul(b, c, nearest),
        Some(Num::from_bits(1_000_017))
    );
    let two = a.checked_mul(b, nearest).unwrap().checked_mul(c, nearest);
    assert_eq!(two, Some(Num::from_bits(1_000_016)));
    // A sign, the floor, and a product past an `i128`, or past a `Num`, give none.
    assert_eq!(
        (-a).checked_mul_mul(b, c, nearest),
        Some(Num::from_bits(-1_000_017))
    );
    assert_eq!(
        a.checked_mul_mul(b, c, Rounding::Floor),
        Some(Num::from_bits(1_000_016))
    );
    assert_eq!(Num::MAX.checked_mul_mul(Num::MAX, Num::MAX, nearest), None);
    let big = Num::from_int(1 << 20).unwrap();
    assert_eq!(big.checked_mul_mul(big, big, nearest), None);
}

#[test]
fn mul_overflow_boundary() {
    let big = Num::from_int(1 << 38).unwrap();
    let two = Num::from_int(2).unwrap();
    // 2³⁸ · −2 = −2³⁹, exactly MIN; 2³⁸ · 2 = 2³⁹ is one past MAX.
    assert_eq!(big.checked_mul(-two, Rounding::NearestEven), Some(Num::MIN));
    assert_eq!(big.checked_mul(two, Rounding::NearestEven), None);
    // Saturating, the one past MAX stops at MAX, and MIN times −1, one past MAX too, as well;
    // the ends of the bits stop at the ends of the range.
    assert_eq!(big.saturating_mul(two, Rounding::NearestEven), Num::MAX);
    assert_eq!(big.saturating_mul(-two, Rounding::NearestEven), Num::MIN);
    assert_eq!(
        Num::MIN.saturating_mul(-Num::ONE, Rounding::NearestEven),
        Num::MAX
    );
    assert_eq!(Num::saturating_from_bits(i128::MAX), Num::MAX);
    assert_eq!(
        Num::saturating_from_bits(i128::from(i64::MIN) - 1),
        Num::MIN
    );
    assert_eq!(Num::saturating_from_bits(-7), Num::from_bits(-7));
}

#[test]
fn div_rounds_to_nearest_even() {
    // (a, b, a / b in bits). 1/3 = 5 592 405.33ε → 5 592 405ε; 2/3 = 11 184 810.67ε → 11 184 811ε.
    let cases = [
        (3 * ONE, 2 * ONE, ONE + HALF),
        (ONE, 4 * ONE, QUARTER),
        (-3 * ONE, 2 * ONE, -(ONE + HALF)),
        (3 * ONE, -2 * ONE, -(ONE + HALF)),
        (-3 * ONE, -2 * ONE, ONE + HALF),
        (ONE, 3 * ONE, 5_592_405),
        (2 * ONE, 3 * ONE, 11_184_811),
        (-2 * ONE, 3 * ONE, -11_184_811),
        (1, 2 * ONE, 0),
        (3, 2 * ONE, 2),
        (5, 2 * ONE, 2),
        (-3, 2 * ONE, -2),
        (1, -2 * ONE, 0),
    ];
    for (a, b, quotient) in cases {
        assert_eq!(n(a) / n(b), n(quotient), "{a} / {b}");
    }
    assert_eq!(Num::ONE.checked_div(Num::ZERO, Rounding::NearestEven), None);
    assert_eq!(
        Num::MIN.checked_div(-Num::EPSILON, Rounding::NearestEven),
        None
    );
    assert_eq!(Num::MIN.checked_div(-Num::ONE, Rounding::NearestEven), None);
}

#[test]
fn each_rounding_takes_its_own_way() {
    // 7ε ÷ 2 = 3.5ε: to the even 4ε, down 3ε, up 4ε; −7ε ÷ 2: −4ε, −4ε, −3ε; 5ε ÷ 2 = 2.5ε: 2ε,
    // 2ε, 3ε, so the three modes give three answers over the two. Each way to halve takes the
    // rounding it is given: times a half, over 2, and times 1 over 2.
    let modes = [Rounding::NearestEven, Rounding::Floor, Rounding::Ceiling];
    let halve = |bits: i64| {
        let halves = [
            modes.map(|mode| n(bits).checked_mul(Num::HALF, mode).unwrap()),
            modes.map(|mode| n(bits).saturating_mul(Num::HALF, mode)),
            modes.map(|mode| n(bits).checked_div_int(2, mode).unwrap()),
            modes.map(|mode| n(bits).checked_mul_div_int(1, 2, mode).unwrap()),
        ];
        assert!(halves.iter().all(|half| *half == halves[0]), "{bits}");
        halves[0]
    };
    assert_eq!(halve(7), [n(4), n(3), n(4)]);
    assert_eq!(halve(-7), [n(-4), n(-4), n(-3)]);
    assert_eq!(halve(5), [n(2), n(2), n(3)]);
    // 1 ÷ 3 = 5 592 405.33ε: 5 592 405ε to nearest and down, 5 592 406ε up; and 1.5 · 1.5 ÷ 0.75
    // = 3 whole every way.
    let third = modes.map(|mode| Num::ONE.checked_div(n(3 * ONE), mode).unwrap());
    assert_eq!(third, [n(5_592_405), n(5_592_405), n(5_592_406)]);
    let (one_half, three_quarters) = (n(ONE + HALF), n(HALF + QUARTER));
    let whole = modes.map(|mode| one_half.checked_mul_div(one_half, three_quarters, mode));
    assert_eq!(whole, [Some(n(3 * ONE)); 3]);
    // A divisor of 0, and a result past the range, give none.
    assert_eq!(Num::ONE.checked_div(Num::ZERO, Rounding::Floor), None);
    assert_eq!(Num::ONE.checked_div_int(0, Rounding::Floor), None);
    assert_eq!(
        Num::ONE.checked_mul_div(Num::ONE, Num::ZERO, Rounding::Floor),
        None
    );
    assert_eq!(Num::ONE.checked_mul_div_int(1, 0, Rounding::Floor), None);
    assert_eq!(Num::MAX.checked_mul_div_int(2, 1, Rounding::Floor), None);
    // A count scales to a count: 3 × 0.5 = 1.5 gives 2, 1 and 2; a count of 2⁶² whole times 1 is
    // itself, and times 0.75 is 3 · 2⁶⁰ exactly, past what a `Num` holds; ε of 2⁶⁴ − 1 is
    // 2⁴⁰ − 2⁻²⁴, 2⁴⁰ up and 2⁴⁰ − 1 down. Below 0 and past `u64` give none.
    let counts = modes.map(|mode| Num::HALF.scale_count(3, mode));
    assert_eq!(counts, [Some(2), Some(1), Some(2)]);
    assert_eq!(
        Num::ONE.scale_count(1 << 62, Rounding::Floor),
        Some(1 << 62)
    );
    let quarters = n(HALF + QUARTER).scale_count(1 << 62, Rounding::Ceiling);
    assert_eq!(quarters, Some(3 << 60));
    let tiny =
        [Rounding::Ceiling, Rounding::Floor].map(|mode| Num::EPSILON.scale_count(u64::MAX, mode));
    assert_eq!(tiny, [Some(1 << 40), Some((1 << 40) - 1)]);
    assert_eq!((-Num::ONE).scale_count(1, Rounding::Floor), None);
    assert_eq!(Num::MAX.scale_count(u64::MAX, Rounding::Floor), None);
}

#[test]
fn int_operands() {
    // 1.5 · 3 = 4.5 exactly; ε/2 ties to 0, 3ε/2 and 5ε/2 tie to 2ε.
    assert_eq!(n(ONE + HALF) * 3, n(4 * ONE + HALF));
    assert_eq!(Num::MAX.checked_mul_int(2), None);
    // A product's ceiling is whole and exact past what a `Num` holds: 0.5 · 3 = 1.5 up to 2,
    // −0.5 · 3 = −1.5 up to −1, a whole product itself, and (2⁶³ − 1)² ÷ 2²⁴, 2¹⁰² − 2⁴⁰ and a
    // bit, up to the next.
    assert_eq!(n(HALF).mul_int_ceil(3), 2);
    assert_eq!(n(-HALF).mul_int_ceil(3), -1);
    assert_eq!(n(3 * ONE).mul_int_ceil(-4), -12);
    assert_eq!(Num::ZERO.mul_int_ceil(i64::MAX), 0);
    assert_eq!(
        Num::MAX.mul_int_ceil(i64::MAX),
        (1_i128 << 102) - (1 << 40) + 1
    );
    assert_eq!(n(1) / 2, n(0));
    assert_eq!(n(3) / 2, n(2));
    assert_eq!(n(5) / 2, n(2));
    assert_eq!(Num::ONE / 3, n(5_592_405));
    assert_eq!(-Num::ONE / 3, n(-5_592_405));
    assert_eq!(Num::ONE.checked_div_int(0, Rounding::NearestEven), None);
    assert_eq!(Num::MIN.checked_div_int(-1, Rounding::NearestEven), None);
    // The ends of the integer operands, past the ±1000 the proptest draws: −MIN is past MAX;
    // ε times i64::MAX is MAX's bits exactly; MIN over i64::MIN is one bit, ε; MAX over
    // i64::MIN is just short of −ε, which rounds to −ε; ONE over i64::MIN, 2⁻³⁹ bits, to 0.
    assert_eq!(Num::MIN.checked_mul_int(-1), None);
    assert_eq!(Num::EPSILON.checked_mul_int(i64::MAX), Some(Num::MAX));
    assert_eq!(Num::MIN / i64::MIN, n(1));
    assert_eq!(Num::MAX / i64::MIN, n(-1));
    assert_eq!(Num::ONE / i64::MIN, Num::ZERO);
    // ε · 1.5 ÷ 3 is ε/2, which ties to 0, where ε · 1.5 rounded first, to 2ε, then ÷ 3 would
    // give ε: one rounding, not two.
    let three = Num::int(3);
    assert_eq!(
        n(1).checked_mul_div(n(ONE + HALF), three, Rounding::NearestEven),
        Some(n(0))
    );
    assert_eq!((n(1) * n(ONE + HALF)) / 3, n(1));
    // Each assigning operator gives what its operator does: 1.5 + 1 − 0.25 = 2.25, · 2 = 4.5,
    // / 1.5 = 3, · 3 = 9, / 4 = 2.25.
    let mut x = n(ONE + HALF);
    x += Num::ONE;
    x -= n(QUARTER);
    assert_eq!(x, n(2 * ONE + QUARTER));
    x *= n(2 * ONE);
    assert_eq!(x, n(4 * ONE + HALF));
    x /= n(ONE + HALF);
    assert_eq!(x, n(3 * ONE));
    x *= 3;
    assert_eq!(x, n(9 * ONE));
    x /= 4;
    assert_eq!(x, n(2 * ONE + QUARTER));
}

#[test]
#[should_panic(expected = "Num overflow in +")]
fn add_overflow_panics() {
    let _ = Num::MAX + Num::EPSILON;
}

#[test]
#[should_panic(expected = "Num division by zero or overflow in /")]
fn div_by_zero_panics() {
    let _ = Num::ONE / Num::ZERO;
}

#[test]
fn serializes_as_its_bits_in_binary_and_as_its_exact_decimal_in_text() {
    let encoded = Binary::encode(&Num::ONE);
    assert_eq!(encoded, Binary::encode(&16_777_216_i64));
    let decoded: Num = Binary::decode(&Binary::encode(&Num::MIN)).unwrap();
    assert_eq!(decoded, Num::MIN);
    // In text, the exact decimal: 2⁻²⁴, the least step, ends at its 24th digit; −2.5 and 3 read
    // back from what they write, and an integer reads as itself.
    let least = n(1);
    let values = BTreeMap::from([("a", n(-5 * HALF)), ("b", Num::int(3)), ("c", least)]);
    let text = Toml::write(&values);
    assert_eq!(
        text,
        "a = \"-2.5\"\nb = \"3\"\nc = \"0.000000059604644775390625\"\n"
    );
    let read =
        |text: &str| Toml::parse::<BTreeMap<String, Num>>(text).map_err(|error| error.to_string());
    assert_eq!(read(&text).unwrap()["a"], n(-5 * HALF));
    assert_eq!(
        read("a = 549755813887").unwrap()["a"],
        Num::int(549_755_813_887)
    );
    assert_eq!(
        read("a = -549755813888").unwrap()["a"],
        Num::int(-549_755_813_888)
    );
    // An integer past what a `Num` holds, a float, and text that is no decimal fail the read.
    for flawed in ["549755813888", "-549755813889", "1.5", "\"1e3\"", "\"\""] {
        assert!(read(&format!("a = {flawed}")).is_err(), "{flawed}");
    }
    assert!(
        read("a = 549755813888")
            .unwrap_err()
            .contains("549755813888 is past what a number holds")
    );
}

/// `numerator / denominator` rounded to nearest, ties to even, by comparing the distances to
/// the two neighbouring integers; `denominator > 0`.
pub(super) const fn nearest_even(numerator: i128, denominator: i128) -> i128 {
    let low = numerator.div_euclid(denominator);
    let high = low + 1;
    let below = numerator - low * denominator;
    let above = high * denominator - numerator;
    if below < above || (below == above && low % 2 == 0) {
        low
    } else {
        high
    }
}

/// `numerator / denominator` rounded by `rounding`, by its floor and the neighbour above:
/// the floor, the neighbour, or the nearer of the two with `nearest_even`.
fn rounded_exactly(numerator: i128, denominator: i128, rounding: Rounding) -> i128 {
    let (numerator, denominator) = if denominator < 0 {
        (-numerator, -denominator)
    } else {
        (numerator, denominator)
    };
    let floor = numerator.div_euclid(denominator);
    match rounding {
        Rounding::NearestEven => nearest_even(numerator, denominator),
        Rounding::Floor => floor,
        Rounding::Ceiling if floor * denominator == numerator => floor,
        Rounding::Ceiling => floor + 1,
    }
}

/// The number of `bits` when they fit, the oracle the exact sums and products are read by.
pub(super) fn exact(bits: i128) -> Option<Num> {
    i64::try_from(bits).ok().map(Num::from_bits)
}

/// A number's bits: of all of `i64`, of a magnitude below 2⁴⁰ or 64, a multiple of a quarter, or
/// an end of the range, each way as likely.
pub(super) fn bits(draw: &mut Draw) -> i64 {
    match draw.pick(6) {
        0 => draw.value(),
        1 => draw.range(-(1_i64 << 40)..(1_i64 << 40)),
        2 => draw.range(-64_i64..64),
        3 => draw.range(-4096_i64..4096) * QUARTER,
        4 => i64::MIN,
        _ => i64::MAX,
    }
}

/// `from_raw_products` by the exact shift and the range check.
fn by_shift(sum: i128) -> Option<Num> {
    let bits = Rounding::NearestEven.shift_right(sum, Num::FRAC_BITS);
    i64::try_from(bits).ok().map(Num::from_bits)
}

#[test]
fn a_raw_sum_rounds_as_the_shift_at_its_edges() {
    // Ties either side of an odd and an even floor, the ends of `i64` in bits, and the ends of
    // `i128`, where the added half wraps.
    let half = 1_i128 << 23;
    let edge = i128::from(i64::MAX) << 24;
    let cases = [
        0,
        half,
        3 * half,
        -half,
        -3 * half,
        half + 1,
        edge,
        edge + half,
        edge + half - 1,
        -edge - (1 << 24),
        -edge - (1 << 24) - half,
        -edge - (1 << 24) - half - 1,
        i128::MAX,
        i128::MAX - half,
        i128::MIN,
        i128::MIN + half,
    ];
    for sum in cases {
        assert_eq!(Num::from_raw_products(sum), by_shift(sum), "{sum}");
    }
}

#[test]
fn a_raw_sum_rounds_as_the_shift() {
    Cases::check(|draw| {
        let sum = draw.value::<i128>();
        let shift = draw.range(0_u32..100);
        let sum = sum >> shift;
        assert_eq!(Num::from_raw_products(sum), by_shift(sum));
    });
}

#[test]
fn add_sub_match_exact_sums() {
    Cases::check(|draw| {
        let a = bits(draw);
        let b = bits(draw);
        assert_eq!(n(a).checked_add(n(b)), exact(i128::from(a) + i128::from(b)));
        assert_eq!(n(a).checked_sub(n(b)), exact(i128::from(a) - i128::from(b)));
    });
}

#[test]
fn mul_matches_exact_rounding() {
    Cases::check(|draw| {
        let a = bits(draw);
        let b = bits(draw);
        let expected = exact(nearest_even(i128::from(a) * i128::from(b), i128::from(ONE)));
        assert_eq!(n(a).checked_mul(n(b), Rounding::NearestEven), expected);
        // Saturating, it is the product where it fits, and an end of the range past it.
        let saturated = expected.unwrap_or(if (a < 0) == (b < 0) {
            Num::MAX
        } else {
            Num::MIN
        });
        assert_eq!(n(a).saturating_mul(n(b), Rounding::NearestEven), saturated);
    });
}

#[test]
fn div_matches_exact_rounding() {
    Cases::check(|draw| {
        let a = bits(draw);
        let b = bits(draw);
        if b == 0 {
            return;
        }
        let numerator = i128::from(a) << 24;
        let expected = if b > 0 {
            nearest_even(numerator, i128::from(b))
        } else {
            nearest_even(-numerator, -i128::from(b))
        };
        assert_eq!(
            n(a).checked_div(n(b), Rounding::NearestEven),
            exact(expected)
        );
    });
}

#[test]
fn int_operands_match_exact() {
    Cases::check(|draw| {
        let a = bits(draw);
        let k = draw.range(-1000_i64..1000);
        assert_eq!(
            n(a).checked_mul_int(k),
            exact(i128::from(a) * i128::from(k))
        );
        if k == 0 {
            return;
        }
        let expected = if k > 0 {
            nearest_even(i128::from(a), i128::from(k))
        } else {
            nearest_even(-i128::from(a), -i128::from(k))
        };
        assert_eq!(
            n(a).checked_div_int(k, Rounding::NearestEven),
            exact(expected)
        );
    });
}

#[test]
fn each_rounding_matches_exact() {
    Cases::check(|draw| {
        let a = bits(draw);
        let b = bits(draw);
        let c = bits(draw);
        let k = draw.range(-1000_i64..1000);
        let m = draw.range(-1000_i64..1000);
        for rounding in [Rounding::NearestEven, Rounding::Floor, Rounding::Ceiling] {
            let rounded = |n: i128, d: i128| exact(rounded_exactly(n, d, rounding));
            let (wide_a, wide_b, wide_c) = (i128::from(a), i128::from(b), i128::from(c));
            let product = rounded(wide_a * wide_b, i128::from(ONE));
            assert_eq!(n(a).checked_mul(n(b), rounding), product);
            let saturated = product.unwrap_or(if (a < 0) == (b < 0) {
                Num::MAX
            } else {
                Num::MIN
            });
            assert_eq!(n(a).saturating_mul(n(b), rounding), saturated);
            let quotient = (b != 0).then(|| rounded(wide_a << 24, wide_b)).flatten();
            assert_eq!(n(a).checked_div(n(b), rounding), quotient);
            let share = (k != 0).then(|| rounded(wide_a, i128::from(k))).flatten();
            assert_eq!(n(a).checked_div_int(k, rounding), share);
            let scaled = (c != 0).then(|| rounded(wide_a * wide_b, wide_c)).flatten();
            assert_eq!(n(a).checked_mul_div(n(b), n(c), rounding), scaled);
            let ratio = (m != 0)
                .then(|| rounded(wide_a * i128::from(k), i128::from(m)))
                .flatten();
            assert_eq!(n(a).checked_mul_div_int(k, m, rounding), ratio);
        }
    });
}

#[test]
fn floor_ceil_round_match_exact() {
    Cases::check(|draw| {
        let a = bits(draw);
        let floor = i128::from(a).div_euclid(i128::from(ONE));
        let twice_rest = 2 * (i128::from(a) - floor * i128::from(ONE));
        let ceil = if twice_rest == 0 { floor } else { floor + 1 };
        let up = match twice_rest.cmp(&i128::from(ONE)) {
            Ordering::Less => false,
            Ordering::Equal => a > 0,
            Ordering::Greater => true,
        };
        let round = if up { floor + 1 } else { floor };
        let x = n(a);
        assert_eq!(i128::from(x.floor()), floor);
        assert_eq!(i128::from(x.ceil()), ceil);
        assert_eq!(i128::from(x.round()), round);
    });
}

#[test]
fn sqrt_exact_cases() {
    // √4 = 2, √2⁻²⁴ = 2⁻¹² = 4096ε, √0.25 = 0.5, √MAX fits.
    assert_eq!(n(4 * ONE).sqrt(), n(2 * ONE));
    assert_eq!(n(1).sqrt(), n(4096));
    assert_eq!(n(QUARTER).sqrt(), n(HALF));
    assert_eq!(Num::ZERO.sqrt(), Num::ZERO);
    assert_eq!(n(-1).checked_sqrt(), None);
    // √(2³⁹ − ε) is 741455.2, 12 439 554 047 902 bits rounded to nearest.
    assert_eq!(Num::MAX.sqrt(), n(12_439_554_047_902));
    // The widest root that fits: (2⁶³ − ½)² = 2¹²⁶ − 2⁶³ + ¼, so 2¹²⁶ − 2⁶³ rounds down to
    // 2⁶³ − 1, and one more rounds up to 2⁶³, which does not fit, as no value from 2¹²⁶ on does.
    assert_eq!(
        Num::from_root_of_bits((1 << 126) - (1 << 63)),
        Some(Num::MAX)
    );
    assert_eq!(Num::from_root_of_bits((1 << 126) - (1 << 63) + 1), None);
    assert_eq!(Num::from_root_of_bits(1 << 126), None);
    assert_eq!(Num::from_root_of_bits(u128::MAX), None);
}

#[test]
#[should_panic(expected = "Num square root of a negative value")]
fn sqrt_of_negative_panics() {
    let _root = n(-ONE).sqrt();
}

fn sqrt_rounds_to_nearest(a: i64) -> bool {
    let root = u128::from(n(a).sqrt().to_bits().cast_unsigned());
    let four_scaled = u128::from(a.cast_unsigned()) << 26;
    (2 * root).saturating_sub(1).pow(2) <= four_scaled && four_scaled < (2 * root + 1).pow(2)
}

#[test]
fn sqrt_is_nearest() {
    Cases::check(|draw| {
        let a = draw.range(0_i64..=i64::MAX);
        assert!(sqrt_rounds_to_nearest(a));
    });
}

#[test]
fn an_integer_converts_exactly_or_is_refused_past_the_range() {
    // Each type whose every value a Num holds converts at its least and greatest value: the value
    // times 2²⁴.
    let num = |value: i64| Num::from_bits(value << Num::FRAC_BITS);
    assert_eq!(
        [Num::from(i8::MIN), Num::from(i8::MAX), Num::from(u8::MAX)],
        [num(-128), num(127), num(255)]
    );
    assert_eq!(
        [
            Num::from(i16::MIN),
            Num::from(i16::MAX),
            Num::from(u16::MAX)
        ],
        [num(-32_768), num(32_767), num(65_535)]
    );
    assert_eq!(
        [
            Num::from(i32::MIN),
            Num::from(i32::MAX),
            Num::from(u32::MAX)
        ],
        [num(-2_147_483_648), num(2_147_483_647), num(4_294_967_295)]
    );
    assert_eq!([Num::from(0_u8), Num::from(0_u32)], [Num::ZERO; 2]);
    // An i64 or a u64 converts within −2³⁹ ≤ value < 2³⁹: −2³⁹ is i64::MIN's bits, 2³⁹ − 1 the
    // greatest whole Num; one past either end is refused.
    let limit = 1_i64 << 39;
    assert_eq!(Num::try_from(-limit), Ok(Num::MIN));
    assert_eq!(Num::try_from(limit - 1), Ok(num(limit - 1)));
    for refused in [-limit - 1, limit, i64::MIN, i64::MAX] {
        assert_eq!(
            Num::try_from(refused),
            Err(IntToNumError::OutOfRange),
            "{refused}"
        );
    }
    let unsigned = u64::try_from(limit).unwrap();
    assert_eq!(Num::try_from(unsigned - 1), Ok(num(limit - 1)));
    assert_eq!(Num::try_from(0_u64), Ok(Num::ZERO));
    for refused in [unsigned, u64::MAX] {
        assert_eq!(
            Num::try_from(refused),
            Err(IntToNumError::OutOfRange),
            "{refused}"
        );
    }
}

#[test]
#[should_panic(expected = "the distance of a number from 0 fits a number")]
fn the_least_number_has_no_distance_from_0() {
    let _ = Num::MIN.abs();
}
