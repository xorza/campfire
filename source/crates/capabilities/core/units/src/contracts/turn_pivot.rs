use campfire_declarations::PerId;
use campfire_math::{Num, Vec3};
use campfire_values::UnitType;

use crate::bodies::facing::Facing;

/// The meters ahead of its center a unit of its type turns about as it turns where it stands, which
/// navigation gives a mover of a pivot, as Zero Hour's `rotateObjAroundLocoPivot` turns a locomotor
/// of a `TurnPivotOffset` (04-capabilities/combat.md, An attacker turns to aim about its pivot).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TurnPivot(Num);

impl TurnPivot {
    pub const fn new(meters: Num) -> Self {
        Self(meters)
    }

    /// The pivot of a unit at `at` facing `facing`, from which it takes its bearings as it turns,
    /// as `rotateObjAroundLocoPivot` turns toward its goal as the pivot sees it.
    pub fn at(self, at: Vec3, facing: Facing) -> Vec3 {
        let [cos, minus_sin] = facing.way();
        at + Vec3::new(cos * self.0, Num::ZERO, minus_sin * self.0)
    }

    /// The center of a unit at `at` that turns from `from` to `to` about its pivot, which stays
    /// where it stood.
    pub fn turned(self, at: Vec3, from: Facing, to: Facing) -> Vec3 {
        let [cos, minus_sin] = from.way();
        let [turned_cos, turned_minus_sin] = to.way();
        at + Vec3::new(
            (cos - turned_cos) * self.0,
            Num::ZERO,
            (minus_sin - turned_minus_sin) * self.0,
        )
    }
}

impl PerId<UnitType> for TurnPivot {
    const SCRIPTS_ONLY: bool = false;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pivot 2 m behind the center, as a wheel's rear axle, turned from 0° to 90°: the pivot
    /// stands at (−2, 0, 0) from the center, and the center swings from 2 m east of it to 2 m
    /// north, the engine's −z, so it moves by (−2, 0, −2), the pivot at (8, 0, 10) before and
    /// after; one of no pivot stays.
    #[test]
    fn a_turn_swings_the_center_about_the_pivot() {
        let at = Vec3::from((10, 0, 10));
        let [east, north] = [0, 90].map(|degrees| Facing::of(Num::int(degrees)));
        let rear = TurnPivot::new(Num::int(-2));
        assert_eq!(rear.turned(at, east, north), Vec3::from((8, 0, 8)));
        assert_eq!(rear.turned(at, east, east), at);
        assert_eq!(TurnPivot::new(Num::ZERO).turned(at, east, north), at);
        assert_eq!(rear.at(at, east), Vec3::from((8, 0, 10)));
        assert_eq!(
            rear.at(Vec3::from((8, 0, 8)), north),
            Vec3::from((8, 0, 10))
        );
    }
}
