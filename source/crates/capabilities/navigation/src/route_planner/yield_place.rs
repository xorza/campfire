use campfire_geometry::Placed;
use campfire_math::Vec3;

use crate::body_index::IndexedBody;
use crate::route_planner::{Passage, RoutePlanner, Scan, Search, Walkable};
use crate::segment::Segment;

impl RoutePlanner {
    /// Where `body`, a unit of `walkable`, steps aside to so that it clears `passage`, as Zero
    /// Hour's `getMoveAwayFromPath` floods outward from the ally for the first free cell off the
    /// path (04-capabilities/navigation.md, A friend yields to the nearest place clear of the
    /// way): `to`, its step off the walker's way, when no static body blocks it there, it clears
    /// the passage there and its body there overlaps none of `asides`, as the units it steps into
    /// step aside in turn; else the center of the cell of the short route's window nearest the
    /// unit by a route's steps that it may stand in, past the short route's blockers and the
    /// walker, and from which it clears the passage and overlaps none of `asides`, at its height,
    /// ties to the lower total, then estimate, then number; `None` with no such cell
    /// (04-capabilities/navigation.md, Friends step aside to places apart). Its caller counts its
    /// work against the tick's.
    pub(crate) fn yield_place(
        &mut self,
        walkable: Walkable<'_>,
        body: IndexedBody,
        to: Vec3,
        passage: Passage<'_>,
        asides: &[IndexedBody],
    ) -> Scan<Option<Vec3>> {
        let window = walkable
            .short
            .expect("a step aside stays in its window")
            .window;
        let mut work = 1;
        let at = |position| IndexedBody { position, ..body };
        let free = |position| {
            let placed = Placed::new(position, body.shape);
            asides.iter().all(|place| !place.overlaps(placed))
        };
        let open = Walkable {
            short: None,
            ..walkable
        };
        if !open.blocks_counting(Segment::new(to, to), &mut work)
            && passage.clears(at(to))
            && free(to)
        {
            return Scan {
                found: Some(to),
                work,
            };
        }
        self.mark_blockers(walkable);
        let grid = walkable.clearance.grid();
        // The walker's own cells lead to no place: the friend would drive through it.
        if let [walker, ..] = passage.points {
            let reach = passage.radius.get() + walkable.clearance.walker().radius.get();
            grid.spans_closer(*walker, reach, |cells| {
                Self::mark(&mut self.overlay, grid, window, cells);
            });
        }
        let from = grid.nearest_cell(body.position);
        self.routes += 1;
        let search = Search {
            to: None,
            at: None,
            seen: 2 * self.routes,
            done: 2 * self.routes + 1,
        };
        self.open.clear();
        self.marks[from] = search.seen;
        self.costs[from] = 0;
        self.open.push(0, 0, Self::number(from));
        let mut place = None;
        while let Some(cell) = self.open.pop() {
            let cell = cell as usize;
            if self.marks[cell] == search.done {
                continue;
            }
            self.marks[cell] = search.done;
            work += 1;
            let center = grid.center(cell, body.position.y);
            let [column, row] = Self::place(grid, cell);
            if Self::passable((&self.overlay, Some(&self.excused)), walkable, column, row)
                && passage.clears(at(center))
                && free(center)
            {
                place = Some(center);
                break;
            }
            self.expand(walkable, cell, search);
        }
        Scan { found: place, work }
    }
}
