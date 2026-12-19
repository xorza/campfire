//! The game's `f32` values as numbers, read from their bits: the engine has no float conversion
//! of its own (07-determinism-core.md, No float converts).

use campfire_math::{Num, Rounding};
use campfire_values::Share;

use crate::zero_hour::format::error::FloatError;

/// The share `value` holds, to the nearest billionth a share holds; none below 0 or past 1.
pub(crate) fn to_share(value: f32) -> Option<Share> {
    if !(0.0..=1.0).contains(&value) {
        return None;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a share from 0 to 1 is from 0 to a billion billionths"
    )]
    let billionths = (f64::from(value) * 1e9).round() as u32;
    Share::billionths(billionths)
}

/// The share of the decimal its data wrote for `value`, the shortest that reads back as `value`,
/// as `Display` writes a float, so the float of a `5%` is 0.05 and not its 0.050000001 rounded
/// to a billionth; none for a decimal below 0, past 1 or of more than nine digits.
pub(crate) fn to_written_share(value: f32) -> Option<Share> {
    if !value.is_finite() {
        return None;
    }
    value.to_string().parse().ok()
}

/// `value` as the game's `f32` nearest it, a tie to the even one: exact for a value of at most
/// 24 significant bits, as a height of the map's steps.
pub(crate) fn of_num(value: Num) -> f32 {
    // The bits round once to the `f32`, and the power of two scales it exactly.
    value.to_bits() as f32 / (1_u32 << Num::FRAC_BITS) as f32
}

/// What a bonus of `factor` adds to a sum of bonuses, `factor` less 1 in the game's `f32`, as
/// `WeaponBonusSet::appendBonuses` adds it; none of one of 1.
pub(crate) fn less_one(factor: f32) -> Result<Option<Num>, FloatError> {
    let added = to_num(factor - 1.0)?;
    Ok((added != Num::ZERO).then_some(added))
}

/// `value` exactly where a step of 2⁻²⁴ holds it, as it holds every value of at least 2⁻¹ that
/// fits, and below rounded once to nearest, ties to even.
pub(crate) fn to_num(value: f32) -> Result<Num, FloatError> {
    if !value.is_finite() {
        return Err(FloatError::NotFinite);
    }
    let bits = value.to_bits();
    let exponent = i32::try_from((bits >> 23) & 0xFF).expect("eight bits");
    let fraction = i128::from(bits & 0x7F_FFFF);
    let (mantissa, power) = if exponent == 0 {
        (fraction, -149)
    } else {
        (fraction | 0x80_0000, exponent - 150)
    };
    // The value is `mantissa · 2^power`, so its bits are `mantissa · 2^(power + 24)`: a left
    // shift below 64 that fits an `i64` or none, or a right shift of at most 125.
    let scaled = power + Num::FRAC_BITS.cast_signed();
    let magnitude = if scaled >= 0 {
        if scaled >= 64 {
            return Err(FloatError::OutOfRange);
        }
        mantissa << scaled
    } else {
        Rounding::NearestEven.shift_right(mantissa, scaled.unsigned_abs())
    };
    let bits = if value.is_sign_negative() {
        -magnitude
    } else {
        magnitude
    };
    let bits = i64::try_from(bits).map_err(|_| FloatError::OutOfRange)?;
    Ok(Num::from_bits(bits))
}

#[cfg(test)]
mod tests;
