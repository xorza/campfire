use campfire_geometry::Bounds;
use campfire_math::{Num, Rounding, Vec3};
use campfire_units::Facing;

use crate::formation_data::FormationData;

/// Where a run's aircraft fly, on the ground plane: from the edge of the map's `play` area
/// nearest `source`, `lead` meters back, in their `formation`, toward `target`, `step` meters a
/// tick within the map's `bounds`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RunCourse {
    pub(crate) lead: Num,
    pub(crate) formation: FormationData,
    pub(crate) source: [Num; 2],
    pub(crate) target: [Num; 2],
    pub(crate) play: Bounds,
    pub(crate) bounds: Bounds,
    pub(crate) step: Num,
}

/// An aircraft of a run as it is laid: its place `index` in the formation and its `offset` there
/// from the lead, where it enters the map's bounds on the ground plane, the way it faces, and the
/// ticks it flies from its start to get there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Laid {
    pub(crate) index: u8,
    pub(crate) offset: [Num; 2],
    pub(crate) at: [Num; 2],
    pub(crate) facing: Facing,
    pub(crate) ticks: u64,
}

impl RunCourse {
    /// Lays each aircraft of the run, the lead first, then the V's arms by turns. Each starts at
    /// the play area's edge nearest the source, the nearest side by its one coordinate, plus its
    /// offset in the V, `lead` back along their heading toward the target, as
    /// `DeliverPayloadNugget` starts its transports `1.5 × DeliveryDistance` back of
    /// `findClosestEdgePoint`; with `d` the unit vector from the target to the edge, aircraft `i`
    /// stands `(d + n) × ⌊(i + 1) / 2⌋ × spacing` off, `n` the quarter turn of `d` that Zero Hour's
    /// counterclockwise turn is, under its `y = −z`, for odd `i`, and its clockwise one for even. A
    /// start outside the bounds enters them as its flight would, at the first whole tick past their
    /// near edge, held to them, and one whose flight never does, beside them, away or with no step,
    /// is laid at none. An edge at the target faces the facing of angle 0, as Zero Hour's
    /// orientation of no length is (strikes-from-the-air.md, A run enters at the play area's edge
    /// nearest its source; strikes-from-the-air.md, A formation is a V behind its lead).
    pub(crate) fn lay(self, mut visit: impl FnMut(Laid)) {
        let edge = self.play.nearest_side(self.source);
        let back = [edge[0] - self.target[0], edge[1] - self.target[1]];
        let facing = Facing::along(back.map(|axis| -axis)).unwrap_or(Facing::of(Num::ZERO));
        let way = facing.way();
        let [dx, dz] = Vec3::new(back[0], Num::ZERO, back[1])
            .normalized()
            .map_or_else(|| way.map(|axis| -axis), |d| [d.x, d.z]);
        for i in 0..self.formation.count.get() {
            let arm = self.formation.spacing * Num::int(i64::from(i.div_ceil(2)));
            let [nx, nz] = if i % 2 == 1 { [dz, -dx] } else { [-dz, dx] };
            let offset = [(dx + nx) * arm, (dz + nz) * arm];
            let start = [
                edge[0] + offset[0] - way[0] * self.lead,
                edge[1] + offset[1] - way[1] * self.lead,
            ];
            let Some(to_bounds) = self.bounds.entry(start, way) else {
                continue;
            };
            let ticks = if to_bounds == Num::ZERO {
                0
            } else {
                // A step of none, or one so short that its count past `Num` holds, never
                // arrives.
                let Some(steps) = to_bounds.checked_div(self.step, Rounding::Ceiling) else {
                    continue;
                };
                u64::try_from(steps.ceil()).expect("a distance into the bounds is not negative")
            };
            let flown = self.step * Num::int(i64::try_from(ticks).expect("a count fits a Num"));
            let entered = [start[0] + way[0] * flown, start[1] + way[1] * flown];
            visit(Laid {
                index: i,
                offset,
                at: self.bounds.clamp_ground(entered),
                facing,
                ticks,
            });
        }
    }
}

#[cfg(test)]
mod tests;
