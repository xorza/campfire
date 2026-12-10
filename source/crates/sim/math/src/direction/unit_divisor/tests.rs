use super::*;
use crate::cases::Cases;
use crate::direction::FRACTION;
use crate::rounding::Rounding;

/// The float estimate, which ARM takes, is the exact division, rounded to nearest, ties to
/// even, for every root from 2⁶² to 2⁶³ and every shift and axis a direction takes, with the
/// estimate's reciprocal off by up to its bound.
#[test]
fn the_estimate_is_the_exact_division() {
    Cases::check(|draw| {
        let root = draw.range((1_u64 << 62)..=(1 << 63));
        let fine = draw.range(0_u32..=62);
        let width = draw.range(1_u32..=47);
        let bits = draw.value::<i64>();
        let error = draw.range(-1_i64..=1);
        // An axis below 2^(width − 1) and a fine shift of at most 61 − width keep the axis at
        // most the length, whose root at this scale is `root`, at least 2⁶².
        let fine = fine % (62 - width);
        let axis = i128::from(bits >> (64 - width));
        let shift = FRACTION + fine;
        let half = f64::from_bits((0.5 / root as f64).to_bits().wrapping_add_signed(error));
        let exact = Rounding::NearestEven.divide(axis << shift, i128::from(root));
        assert_eq!(
            i128::from(portable::UnitDivisor::new(root, half, shift).unit(axis)),
            exact
        );
    });
}
