use std::ops::RangeInclusive;

/// Bresenham's walk over cells from the cell `start` to `end`, as the original's
/// (`PartitionManager::iterateCellsAlongLine`, `BaseHeightMapRenderObjClass::isClearLineOfSight`):
/// the axis of the larger delta steps each time, the other when the numerator, from half the
/// denominator, passes it. Each cell is reached in closed form, so a walk costs the cells it
/// visits and not the length of its line.
#[derive(Debug, Clone, Copy)]
pub(super) struct CellLine {
    start: [i64; 2],
    step: [i128; 2],
    major: usize,
    add: i128,
    denominator: i128,
}

impl CellLine {
    pub(super) fn new(start: [i64; 2], end: [i64; 2]) -> Self {
        let delta = [0, 1].map(|axis| i128::from(end[axis]).abs_diff(i128::from(start[axis])));
        let step = [0, 1].map(|axis| if end[axis] >= start[axis] { 1 } else { -1 });
        let major = usize::from(delta[0] < delta[1]);
        let [denominator, add] = [delta[major], delta[1 - major]]
            .map(|value| i128::try_from(value).expect("a walk's delta within the world's bound"));
        Self {
            start,
            step,
            major,
            add,
            denominator,
        }
    }

    /// Its steps from its first cell to its last: the larger of its deltas.
    pub(super) const fn steps(&self) -> i128 {
        self.denominator
    }

    /// The steps, from its first cell's 0 to its last's `steps`, whose cells' index on the axis
    /// of the larger delta lies in `0..counts`.
    pub(super) fn within(&self, counts: [i64; 2]) -> RangeInclusive<i128> {
        let major = self.major;
        let origin = i128::from(self.start[major]);
        let [low, high] = [-origin, i128::from(counts[major]) - 1 - origin];
        let [low, high] = if self.step[major] > 0 {
            [low, high]
        } else {
            [-high, -low]
        };
        low.max(0)..=high.min(self.denominator)
    }

    /// The cell after `taken` steps: the numerator passed the denominator once per step of the
    /// other axis.
    pub(super) fn at(&self, taken: i128) -> [i64; 2] {
        let minor = 1 - self.major;
        let minor_steps = (self.denominator / 2 + taken * self.add)
            .checked_div(self.denominator)
            .unwrap_or(0);
        let mut at = [0; 2];
        for (axis, steps) in [(self.major, taken), (minor, minor_steps)] {
            let moved = i128::from(self.start[axis]) + self.step[axis] * steps;
            at[axis] = i64::try_from(moved).expect("a walk's cell between its ends");
        }
        at
    }
}
