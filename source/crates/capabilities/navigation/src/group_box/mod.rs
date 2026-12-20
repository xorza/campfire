use campfire_geometry::Bounds;
use campfire_math::{Distance, Num, Vec3};

/// The smallest rectangle of the ground plane, its sides along x and z, that holds a group's
/// positions, each corner `[x, z]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupBox {
    low: [Num; 2],
    high: [Num; 2],
}

/// A unit of a group a box holds: where it stands, and how far from the group's goal the offset
/// it keeps there reaches at most, none for its whole offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupMember {
    pub position: Vec3,
    pub reach: Option<Distance>,
}

impl GroupBox {
    /// The box of `positions`; `None` for none.
    pub fn of(positions: impl IntoIterator<Item = Vec3>) -> Option<Self> {
        positions.into_iter().fold(None, |held: Option<Self>, at| {
            let point = [at.x, at.z];
            Some(held.map_or(
                Self {
                    low: point,
                    high: point,
                },
                |held| Self {
                    low: [held.low[0].min(at.x), held.low[1].min(at.z)],
                    high: [held.high[0].max(at.x), held.high[1].max(at.z)],
                },
            ))
        })
    }

    /// The box's midpoint: each coordinate the half of its two ends' sum, rounded toward negative
    /// infinity.
    pub(crate) fn center(self) -> [Num; 2] {
        // Both ends lie within the world's bound, far inside an i64's half.
        let mid = |axis: usize| {
            Num::from_bits((self.low[axis].to_bits() + self.high[axis].to_bits()) >> 1)
        };
        [mid(0), mid(1)]
    }

    /// Whether `point` lies inside the box or on its edge.
    pub fn holds(self, [x, z]: [Num; 2]) -> bool {
        self.low[0] <= x && x <= self.high[0] && self.low[1] <= z && z <= self.high[1]
    }

    /// The goal of `member` of a group ordered to `goal`, a point within `bounds`: outside the
    /// box, as `kept_goal` keeps it; inside the box or on its edge, `goal` itself.
    pub fn goal_of(self, member: GroupMember, goal: [Num; 2], bounds: Bounds) -> [Num; 2] {
        if self.holds(goal) {
            return goal;
        }
        self.kept_goal(member, goal, bounds)
    }

    /// The goal of `member` of a group ordered to `goal`, a point within `bounds`, that keeps its
    /// offset from the center wherever `goal` lies, as a waypoint takes it: `goal` plus the
    /// offset, cut to the member's reach along its way, each axis rounded once to nearest, then
    /// taken into the bounds (04-capabilities/control.md, A group's waypoint keeps each unit's
    /// offset; 04-capabilities/navigation.md, A group's offset reaches a few of its unit's radii).
    pub fn kept_goal(self, member: GroupMember, goal: [Num; 2], bounds: Bounds) -> [Num; 2] {
        let [cx, cz] = self.center();
        let GroupMember { position, reach } = member;
        let kept = [goal[0] + (position.x - cx), goal[1] + (position.z - cz)];
        let kept = reach.map_or(kept, |reach| {
            let ground = |[x, z]: [Num; 2]| Vec3::new(x, Num::ZERO, z);
            let cut = ground(goal).step_toward(ground(kept), reach.get());
            [cut.x, cut.z]
        });
        bounds.clamp_ground(kept)
    }
}

#[cfg(test)]
mod tests;
