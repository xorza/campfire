use campfire_geometry::Placed;
use campfire_math::Vec3;

use crate::body_index::IndexedBody;
use crate::deck_joins::LayerSide;
use crate::route_planner::{Passage, RoutePlanner, Scan, Search, Walkable};
use crate::segment::Segment;

impl RoutePlanner {
    /// Where `body`, a unit of `walkable`, steps aside to so that it clears `passage`, as Zero
    /// Hour's `getMoveAwayFromPath` floods outward from the ally for the first free cell off the
    /// path (04-capabilities/navigation.md, A friend yields to the nearest place clear of the
    /// way): `to`, its step off the walker's way, when no static body blocks it there, a route to
    /// it ends on its own layer, it clears the passage there and its body there overlaps none of
    /// `asides` on that layer, as the units it steps into step aside in turn; else the center of
    /// the cell of the short route's window nearest the unit by a route's steps, which pay for
    /// each cell a friend the short route crosses holds (04-capabilities/navigation.md, A friend
    /// yields across the friends it may not move), that it may stand in, past the short route's
    /// blockers, the friends it crosses and the walker, on its layer or, across the decks from an
    /// entry, its twin's, as the original's flood changes layers (04-capabilities/navigation.md,
    /// A friend yields across the decks), on which a route to it ends, and from which it clears
    /// the passage and overlaps none of `asides` on that layer, at its height, ties to the lower
    /// total, then estimate, then number; its body there, on the place's layer, or `None` with no
    /// such cell (04-capabilities/navigation.md, Friends step aside to places apart). Its caller
    /// counts its work against the tick's.
    pub(crate) fn yield_place(
        &mut self,
        walkable: Walkable<'_>,
        body: IndexedBody,
        to: Vec3,
        passage: Passage<'_>,
        asides: &[IndexedBody],
    ) -> Scan<Option<IndexedBody>> {
        let window = walkable
            .short
            .expect("a step aside stays in its window")
            .window;
        let mut work = 1;
        let own = walkable.clearance.walker().layer;
        let at = |position, side| IndexedBody {
            position,
            layers: match side {
                LayerSide::Own => own,
                LayerSide::Twin => walkable.twin.expect("a twin's side").layer(),
            }
            .into(),
            ..body
        };
        // A place on `side` that a route to it ends on, as a point over a deck is the deck's
        // (04-capabilities/navigation.md, A goal over a deck is on it), and that clears the
        // passage and the places others step aside to on its layer.
        let takes = |place: IndexedBody, side| {
            let lands = walkable
                .twin
                .is_none_or(|twin| twin.takes(place.position) == (side == LayerSide::Twin));
            let placed = Placed::new(place.position, place.shape);
            lands
                && passage.clears(place)
                && asides
                    .iter()
                    .filter(|aside| aside.layers == place.layers)
                    .all(|aside| !aside.overlaps(placed))
        };
        let open = Walkable {
            short: None,
            twin: None,
            ..walkable
        };
        let stepped = at(to, LayerSide::Own);
        if !open.blocks_counting(Segment::new(to, to), &mut work) && takes(stepped, LayerSide::Own)
        {
            return Scan {
                found: Some(stepped),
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
        while let Some(node) = self.open.pop() {
            let node = node as usize;
            if self.marks[node] == search.done {
                continue;
            }
            self.marks[node] = search.done;
            work += 1;
            let (side, cell) = self.of_node(node);
            let [column, row] = Self::place(grid, cell);
            // The twin's layer holds no window of its own: the flood stays in the walker's.
            if !window.contains(column, row) {
                continue;
            }
            let excused = (side == LayerSide::Own).then_some(&*self.excused);
            let center = at(grid.center(cell, body.position.y), side);
            let crossed = side == LayerSide::Own && self.crosses(walkable, [column, row]);
            if !crossed
                && Self::passable((&self.overlay, excused), walkable.on(side), column, row)
                && takes(center, side)
            {
                place = Some(center);
                break;
            }
            self.expand(walkable, node, search);
        }
        Scan { found: place, work }
    }
}
