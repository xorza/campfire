use campfire_math::{Num, Vec3};

use crate::error::GridReachError;
use crate::grid_order::GridOrder;

/// A search of the ground grid of its reach's gap round `position`, within its reach's steps of
/// it, for the nearest point a test passes: by distance, then by angle from `+x`, as a facing
/// turns, each compared exactly (04-capabilities/navigation.md, A script finds room near a point).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridSearch {
    pub position: Vec3,
    pub reach: GridReach,
}

/// How far a grid search reaches: the gap of its grid, above 0, and how many gaps, at most
/// `GridOrder::MAX_STEPS`, checked where it is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridReach {
    gap: Num,
    steps: u32,
}

impl GridReach {
    /// The reach of `steps` gaps of `gap`; an error for a gap not above 0 or steps past the most.
    pub const fn new(gap: Num, steps: u32) -> Result<Self, GridReachError> {
        if gap.to_bits() <= 0 {
            return Err(GridReachError::Gap(gap));
        }
        if steps > GridOrder::MAX_STEPS {
            return Err(GridReachError::Steps(steps));
        }
        Ok(Self { gap, steps })
    }

    pub const fn gap(self) -> Num {
        self.gap
    }

    pub const fn steps(self) -> u32 {
        self.steps
    }
}

impl GridSearch {
    /// The nearest point of the grid, by `order`, where `passes` holds; none when no point within
    /// the bound of the world does.
    pub fn nearest(self, order: &GridOrder, mut passes: impl FnMut(Vec3) -> bool) -> Option<Vec3> {
        let Self {
            position,
            reach: GridReach { gap, steps },
        } = self;
        let gap_bits = i128::from(gap.to_bits());
        let most = i64::from(steps) * i64::from(steps);
        let step = |count: i16| {
            i64::try_from(i128::from(count) * gap_bits)
                .ok()
                .map(Num::from_bits)
        };
        (order.steps().iter())
            .take_while(|&&step| GridOrder::square(step) <= most)
            .find_map(|&[i, j]| {
                let at = step(i)
                    .zip(step(j))
                    .and_then(|(x, z)| position.checked_add(Vec3::new(x, Num::ZERO, z)))?;
                (at.within_bound() && passes(at)).then_some(at)
            })
    }
}

#[cfg(test)]
mod tests;
