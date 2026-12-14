use std::num::NonZeroUsize;

use campfire_math::{Num, Rounding, SinCos, Vec3};
use serde::{Deserialize, Serialize};

/// `scatter = { near, far, gap }`: each unit of a spawn stands at the first point free of bodies
/// on rings about the place the spawn applies to, from a radius drawn between the two of `near`
/// out to `far`, `gap` apart, the first ring at one angle drawn whole and each next tried by
/// angles to either side of it, `gap` apart on the ring, as Zero Hour's `findPositionAround`
/// places a `SpreadFormation`'s objects; a point is free when no targetable body comes within
/// `gap` of it, nor a unit the spawn placed before; with none free within `PROBES_MOST` points,
/// it stands at the place (04-capabilities/actions.md, A spawn may count and scatter).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpawnScatter {
    pub near: [Num; 2],
    pub far: Num,
    pub gap: Num,
}

impl SpawnScatter {
    /// The most points a unit's search tries, a bound past the rings any map's scatter needs.
    pub const PROBES_MOST: usize = 4096;

    /// Whether its numbers hold: a gap above 0, and `near` from 0, in order, up to `far`.
    pub fn holds(self) -> bool {
        let [least, most] = self.near;
        self.gap > Num::ZERO && Num::ZERO <= least && least <= most && most <= self.far
    }

    /// The point a unit of the spawn stands at about `center`: the first point `free` lets, of
    /// a radius and a first angle `draw` draws, each of `len` entries as likely; `center` when
    /// none is free.
    pub(crate) fn place(
        self,
        center: Vec3,
        mut draw: impl FnMut(NonZeroUsize) -> usize,
        mut free: impl FnMut(Vec3) -> bool,
    ) -> Vec3 {
        debug_assert!(
            self.holds(),
            "the rule refuses a scatter that does not hold"
        );
        let [least, most] = self.near;
        let span = |bits: i64| {
            usize::try_from(bits)
                .ok()
                .and_then(|bits| NonZeroUsize::new(bits + 1))
                .expect("a span of a Num's bits fits a usize")
        };
        let drawn = |drawn: usize| i64::try_from(drawn).expect("a drawn bit fits an i64");
        let first =
            Num::from_bits(least.to_bits() + drawn(draw(span(most.to_bits() - least.to_bits()))));
        let turn = Num::int(360).to_bits();
        let start = Num::from_bits(drawn(draw(span(turn - 1))));
        let mut left = Self::PROBES_MOST;
        let mut ring = Some(first);
        while let Some(radius) = ring.filter(|&radius| radius <= self.far) {
            // The first ring tries its one angle; each next one, angles `gap` apart on it, to
            // either side of the first, half a turn each way.
            let (samples, spacing) = if radius == first {
                (1, Num::ZERO)
            } else {
                let samples = Num::int(3)
                    .checked_mul_div(radius, self.gap, Rounding::Ceiling)
                    .map_or(i64::MAX, Num::ceil);
                let spacing = Num::int(60).checked_mul_div(self.gap, radius, Rounding::NearestEven);
                (samples, spacing.unwrap_or(Num::ZERO))
            };
            for at in 0..samples {
                let turned = spacing.checked_mul_int(at);
                let sides = [
                    turned,
                    turned.filter(|_| at != 0).and_then(Num::checked_neg),
                ];
                for side in sides.into_iter().flatten() {
                    if left == 0 {
                        return center;
                    }
                    left -= 1;
                    let offset = Vec3::new(radius, Num::ZERO, Num::ZERO);
                    let angle = start.checked_add(side);
                    let point = angle.and_then(|angle| {
                        center.checked_add(offset.rotated_y(SinCos::of_degrees(angle)))
                    });
                    if let Some(point) = point.filter(|&point| free(point)) {
                        return point;
                    }
                }
            }
            ring = radius.checked_add(self.gap);
        }
        center
    }
}

#[cfg(test)]
mod tests;
