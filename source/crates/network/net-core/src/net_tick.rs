use core::ops::{Add, AddAssign, Sub, SubAssign};

#[cfg(feature = "reflect")]
use bevy_reflect::Reflect;
use serde::{Deserialize, Serialize};

/// Monotonically increasing simulation tick shared by the server and clients (11-net-stack/time.md,
/// The tick family saturates).
///
/// Unlike packet and message sequence IDs, ticks are numerically ordered and do not wrap. At
/// 60 Hz, exhausting the `u32` range takes more than two years of continuous runtime. Arithmetic
/// that produces another [`NetTick`] saturates at `0` or [`u32::MAX`] instead of wrapping; signed
/// tick differences saturate to the `i32` range.
#[repr(transparent)]
#[derive(
    Serialize, Deserialize, Clone, Copy, Debug, Eq, Hash, PartialEq, Ord, PartialOrd, Default,
)]
#[cfg_attr(feature = "reflect", derive(Reflect))]
pub struct NetTick(u32);

impl NetTick {
    pub const fn new(tick: u32) -> Self {
        Self(tick)
    }

    /// The tick's number.
    pub const fn get(self) -> u32 {
        self.0
    }

    /// The tick `by` ticks on, or back when `by` is negative.
    #[must_use]
    pub const fn offset(self, by: i32) -> Self {
        Self(self.0.saturating_add_signed(by))
    }
}

/// The signed count of ticks from `rhs` to this one.
impl Sub for NetTick {
    type Output = i32;

    fn sub(self, rhs: Self) -> Self::Output {
        let difference = i64::from(self.0) - i64::from(rhs.0);
        i32::try_from(difference).unwrap_or(if difference < 0 { i32::MIN } else { i32::MAX })
    }
}

impl Add<u32> for NetTick {
    type Output = Self;

    fn add(self, rhs: u32) -> Self::Output {
        Self(self.0.saturating_add(rhs))
    }
}

impl Sub<u32> for NetTick {
    type Output = Self;

    fn sub(self, rhs: u32) -> Self::Output {
        Self(self.0.saturating_sub(rhs))
    }
}

impl AddAssign<u32> for NetTick {
    fn add_assign(&mut self, rhs: u32) {
        *self = *self + rhs;
    }
}

impl SubAssign<u32> for NetTick {
    fn sub_assign(&mut self, rhs: u32) {
        *self = *self - rhs;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tick orders by its number, and each of its operators saturates at the ends of `u32`,
    /// the signed difference of two at those of `i32`.
    #[test]
    fn a_tick_orders_by_its_number_and_saturates() {
        let (first, last) = (NetTick::new(0), NetTick::new(u32::MAX));
        assert!(last > first);
        assert_eq!(NetTick::new(7).get(), 7);
        assert_eq!(first - 1, first);
        assert_eq!(last + 1, last);
        assert_eq!(NetTick::new(10) + 5, NetTick::new(15));
        assert_eq!(NetTick::new(10) - 4, NetTick::new(6));
        assert_eq!(NetTick::new(10).offset(-20), first);
        assert_eq!(NetTick::new(10).offset(-3), NetTick::new(7));
        assert_eq!(NetTick::new(10).offset(3), NetTick::new(13));
        assert_eq!(last.offset(1), last);
        assert_eq!(last - first, i32::MAX);
        assert_eq!(first - last, i32::MIN);
        assert_eq!(NetTick::new(3) - NetTick::new(5), -2);
        let mut tick = NetTick::new(5);
        tick += 2;
        assert_eq!(tick, NetTick::new(7));
        tick -= 9;
        assert_eq!(tick, first);
    }
}
