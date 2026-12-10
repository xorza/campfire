use campfire_geometry::GridSearch;
use campfire_math::{Num, Vec3};

/// Which points of a search's grid have room and connect, room by room along the grid's axes,
/// to a point at the search's edge, one past which the next step would leave it: found as each
/// is asked, so a search on open ground tests the room of one line of points, and kept by the
/// script view's column, so a search allocates nothing (04-capabilities/navigation.md, A room
/// near a point connects).
#[derive(Debug, Default)]
pub(crate) struct SearchFlood {
    steps: i64,
    /// What is known of each point of the square of `steps` round the center, by its steps.
    points: Vec<Point>,
    /// The points a walk has yet to visit.
    stack: Vec<[i64; 2]>,
    /// The points of room the walk under way visited, by their place in `points`.
    walked: Vec<usize>,
}

/// What a flood knows of a point.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Point {
    #[default]
    Untested,
    /// It has no room.
    Walled,
    /// It has room, and the walk under way visited it.
    Walked,
    /// It has room and connects to the search's edge.
    Connected,
    /// It has room, and no step from it, room by room, reaches the search's edge.
    Enclosed,
}

impl SearchFlood {
    const AXES: [[i64; 2]; 4] = [[1, 0], [-1, 0], [0, 1], [0, -1]];

    /// Forgets every point, for a search of `grid`.
    pub(crate) fn begin(&mut self, grid: GridSearch) {
        self.steps = i64::from(grid.reach.steps());
        let side = usize::try_from(2 * self.steps + 1).expect("a search's side fits usize");
        self.points.clear();
        self.points.resize(side * side, Point::Untested);
    }

    /// Whether `position`, a point of `grid`, the search it began, has room and connects, room by
    /// room, to the search's edge. It walks depth first from the point, and asks `room` of a
    /// point as it visits it, once a point in all its calls; the walk ends at the first point of
    /// the edge, or beside one an earlier walk connected.
    pub(crate) fn connects(
        &mut self,
        grid: GridSearch,
        position: Vec3,
        room: impl Fn(Vec3) -> bool,
    ) -> bool {
        let Some(start) = self.step_of(grid, position) else {
            return false;
        };
        match self.points[self.index(start)] {
            Point::Untested => {}
            Point::Connected => return true,
            Point::Walled | Point::Enclosed => return false,
            Point::Walked => unreachable!("no walk is under way"),
        }
        debug_assert!(self.stack.is_empty(), "no walk is under way");
        debug_assert!(self.walked.is_empty(), "no walk is under way");
        self.stack.push(start);
        let mut connects = false;
        while let Some(step) = self.stack.pop() {
            let at = self.index(step);
            // A point two of the walk's points stepped to is on the stack twice.
            if self.points[at] != Point::Untested {
                continue;
            }
            if !Self::place(grid, step).is_some_and(&room) {
                self.points[at] = Point::Walled;
                continue;
            }
            self.points[at] = Point::Walked;
            self.walked.push(at);
            let next = Self::AXES.map(|[i, j]| [step[0] + i, step[1] + j]);
            let ends = |&next: &[i64; 2]| {
                !self.inside(next) || self.points[self.index(next)] == Point::Connected
            };
            if next.iter().any(ends) {
                connects = true;
                break;
            }
            // The others are walled, enclosed or the walk's own.
            for next in next {
                if self.points[self.index(next)] == Point::Untested {
                    self.stack.push(next);
                }
            }
        }
        self.stack.clear();
        // Every point the walk visited connects to its start, so they share its end.
        let end = if connects {
            Point::Connected
        } else {
            Point::Enclosed
        };
        for at in self.walked.drain(..) {
            self.points[at] = end;
        }
        connects
    }

    /// Whether `position`, a point of `grid` that `connects` was asked of, has room.
    pub(crate) fn has_room(&self, grid: GridSearch, position: Vec3) -> bool {
        let known = self
            .step_of(grid, position)
            .map(|step| self.points[self.index(step)]);
        debug_assert_ne!(known, Some(Point::Untested), "a point that was asked of");
        matches!(known, Some(Point::Connected | Point::Enclosed))
    }

    /// Whether the point `step` steps from the center is one of the search.
    const fn inside(&self, [i, j]: [i64; 2]) -> bool {
        i * i + j * j <= self.steps * self.steps
    }

    /// The place in `points` of a point of the search.
    fn index(&self, [i, j]: [i64; 2]) -> usize {
        debug_assert!(self.inside([i, j]), "a point of the search");
        let side = 2 * self.steps + 1;
        usize::try_from((i + self.steps) * side + (j + self.steps)).expect("a step inside")
    }

    /// The steps of `position`, a point of `grid`, from its center; none for one past the
    /// search.
    fn step_of(&self, grid: GridSearch, position: Vec3) -> Option<[i64; 2]> {
        let gap = i128::from(grid.reach.gap().to_bits());
        let step = |at: Num, center: Num| {
            let bits = i128::from(at.to_bits()) - i128::from(center.to_bits());
            i64::try_from(bits / gap).expect("a point of the search")
        };
        let step = [
            step(position.x, grid.position.x),
            step(position.z, grid.position.z),
        ];
        self.inside(step).then_some(step)
    }

    /// Where the point `step` steps from `grid`'s center lies; none past the world's bound.
    fn place(grid: GridSearch, [i, j]: [i64; 2]) -> Option<Vec3> {
        let step = |count: i64| {
            i64::try_from(i128::from(count) * i128::from(grid.reach.gap().to_bits()))
                .ok()
                .map(Num::from_bits)
        };
        let offset = Vec3::new(step(i)?, Num::ZERO, step(j)?);
        grid.position
            .checked_add(offset)
            .filter(|at| at.within_bound())
    }
}

#[cfg(test)]
mod tests;
