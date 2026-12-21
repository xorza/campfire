use crate::cases::Cases;
use crate::num::Num;
use crate::num::error::ParseNumError;
use crate::num::tests::{HALF, ONE, QUARTER, bits, exact, n, nearest_even};

#[test]
fn parse_reads_exact_decimals() {
    // 2⁻²⁴ = 0.000000059604644775390625, 2⁻²⁵ = 0.0000000298023223876953125 (25 digits).
    let cases = [
        ("0", 0),
        ("-0", 0),
        ("1", ONE),
        ("7.5", 7 * ONE + HALF),
        ("-0.25", -QUARTER),
        ("0.000000059604644775390625", 1),
        // Exactly half of ε ties to the even 0; any later non-zero digit moves it above the tie.
        ("0.0000000298023223876953125", 0),
        ("0.00000002980232238769531250000000001", 1),
        ("0.0000000298023223876953124999999999", 0),
        // 1.5ε ties to the even 2ε; −0.5ε ties to 0.
        ("0.0000000894069671630859375", 2),
        ("-0.0000000298023223876953125", 0),
        // 2³⁹ − 2⁻²⁴ and −2³⁹ are MAX and MIN.
        ("549755813887.999999940395355224609375", i64::MAX),
        // The midpoint between MAX and 2³⁹ is 2³⁹ − 2.98…·10⁻⁸; 3·10⁻⁸ below 2³⁹ is under it.
        ("549755813887.99999997", i64::MAX),
        ("-549755813888", i64::MIN),
        // Less than half an ε below −2³⁹ still rounds to MIN.
        ("-549755813888.00000000000000000000000001", i64::MIN),
        ("000123.500", 123 * ONE + HALF),
    ];
    for (text, bits) in cases {
        assert_eq!(text.parse::<Num>(), Ok(n(bits)), "{text}");
    }
}

#[test]
fn parse_rejects_bad_text() {
    for text in [
        "", "-", "+1", "1.", ".5", "1.2.3", " 1", "1 ", "1e3", "1_000", "--1", "0x10",
    ] {
        assert_eq!(
            text.parse::<Num>(),
            Err(ParseNumError::Malformed),
            "{text:?}"
        );
    }
    for text in [
        "549755813888",
        "549755813887.99999998",
        "-549755813888.00000003",
        "99999999999999999999999999999999999999999",
    ] {
        assert_eq!(
            text.parse::<Num>(),
            Err(ParseNumError::OutOfRange),
            "{text}"
        );
    }
}

#[test]
fn display_is_exact() {
    let cases = [
        (0, "0"),
        (ONE, "1"),
        (7 * ONE + HALF, "7.5"),
        (-QUARTER, "-0.25"),
        (1, "0.000000059604644775390625"),
        (-1, "-0.000000059604644775390625"),
        (i64::MAX, "549755813887.999999940395355224609375"),
        (i64::MIN, "-549755813888"),
    ];
    for (bits, text) in cases {
        assert_eq!(n(bits).to_string(), text);
    }
    assert_eq!(
        format!("{:>6}|{:<6}|", Num::ONE, Num::ONE),
        "     1|1     |"
    );
}

#[test]
fn debug_is_the_shortest_decimal_that_reads_back() {
    // ε = 5.96…·10⁻⁸: 6·10⁻⁸ · 2²⁴ = 1.007 rounds to 1, and 1·10⁻⁷ · 2²⁴ = 1.68 rounds to 2.
    // MAX's fraction 1 − ε = 0.99999994039…: 0.99999994 · 2²⁴ = 16777214.99 rounds to 2²⁴ − 1,
    // and 0.9999999 · 2²⁴ = 16777214.32 to 2²⁴ − 2.
    let cases = [
        (0, "0"),
        (ONE, "1"),
        (7 * ONE + HALF, "7.5"),
        (-QUARTER, "-0.25"),
        (1, "0.00000006"),
        (-1, "-0.00000006"),
        (i64::MAX, "549755813887.99999994"),
        (i64::MIN, "-549755813888"),
    ];
    for (bits, text) in cases {
        assert_eq!(format!("{:?}", n(bits)), text);
    }
    for text in ["0.1", "999.8", "-12.345"] {
        let value = text.parse::<Num>().unwrap();
        assert_eq!(format!("{value:?}"), text);
        assert_ne!(value.to_string(), text, "{text} is no exact `Num`");
    }
    assert_eq!(format!("{:>6}|", n(7 * ONE + HALF)), "   7.5|");
}

#[test]
#[should_panic = "a `Num` prints whole"]
fn display_with_a_precision_panics() {
    let _ = format!("{:.2}", n(7 * ONE + HALF));
}

#[test]
#[should_panic = "a `Num` prints whole"]
fn debug_with_a_precision_panics() {
    let _ = format!("{:.2?}", n(7 * ONE + HALF));
}

#[test]
fn display_parses_back() {
    Cases::check(|draw| {
        let a = bits(draw);
        assert_eq!(n(a).to_string().parse::<Num>(), Ok(n(a)));
    });
}

#[test]
fn debug_parses_back_and_no_shorter_decimal_does() {
    Cases::check(|draw| {
        let a = bits(draw);
        let text = format!("{:?}", n(a));
        assert_eq!(text.parse::<Num>(), Ok(n(a)));
        if let Some((_, frac)) = text.split_once('.') {
            // The nearest decimal of one digit fewer is the only one of that length that could
            // read back: each other one lies farther from the value.
            let shorter = &frac[..frac.len() - 1];
            let scale = 10_i128.pow(u32::try_from(shorter.len()).unwrap());
            let value = i128::from(n(a).to_bits()).abs();
            let nearest = nearest_even(value * scale, 1 << 24);
            let sign = if a < 0 { "-" } else { "" };
            let (whole, part) = (nearest / scale, nearest % scale);
            let digits = shorter.len();
            let candidate = if digits == 0 {
                format!("{sign}{whole}")
            } else {
                format!("{sign}{whole}.{part:0digits$}")
            };
            assert_ne!(
                candidate.parse::<Num>(),
                Ok(n(a)),
                "{candidate} reads back too"
            );
        }
    });
}

#[test]
fn parse_matches_exact_rounding() {
    Cases::check(|draw| {
        let negative = draw.value::<bool>();
        let int = draw.range(0_u64..1_000_000_000_000);
        // Up to 18 digits of a fraction, as many of each length.
        let digits = draw.range(0_u8..=18);
        let frac: String = (0..digits)
            .map(|_| char::from(b'0' + draw.range(0_u8..=9)))
            .collect();
        let text = format!(
            "{}{int}{}{frac}",
            if negative { "-" } else { "" },
            if frac.is_empty() { "" } else { "." }
        );
        let scale = 10_i128.pow(u32::try_from(frac.len()).unwrap());
        let digits = i128::from(int) * scale + frac.parse::<i128>().unwrap_or(0);
        let magnitude = nearest_even(digits << 24, scale);
        let expected = exact(if negative { -magnitude } else { magnitude });
        assert_eq!(text.parse::<Num>().ok(), expected);
    });
}
