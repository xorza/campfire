use std::cmp::Ordering;
use std::ops::{ControlFlow, Range};

use campfire_geometry::{BodyGrid, Indexed, Placed};
use campfire_math::{Direction, Distance, Num, Vec3};
use campfire_names::Filter;
use campfire_sim::StableId;
use campfire_units::Layer;
use campfire_values::{Relations, TagSet, Team};

use crate::aside_depth::AsideDepth;
use crate::blocking::Bearing;
use crate::body_index::opening::BodyOpening;
use crate::body_index::{BodyIndex, IndexedBody};
use crate::body_layers::BodyLayers;
use crate::crush_spec::CrushSide;
use crate::gait::Gait;
use crate::moves::Moves;
use crate::pathing_grid::PathingGrid;
use crate::planned_legs::PlannedLegs;
use crate::route_budget::RouteBudget;
use crate::route_planner::{RoutePlanner, Short, Walkable, Window};
use crate::segment::Segment;
use crate::walker::Walker;

/// Steers walkers round the units in their way, by short routes in a window of cells around each.
/// It keeps between ticks the index of the units that stand, the grid of those that walk, and
/// the buffers each tick refills, so a tick allocates nothing once they have grown.
#[derive(Debug, Default)]
pub(crate) struct Steering {
    standing: BodyIndex,
    /// The bodies of the units that stand, by stable id.
    still: Vec<IndexedBody>,
    /// The units that stand as a crusher reads them, by stable id: a crusher's short route passes
    /// through those it crushes.
    still_sides: Vec<(StableId, CrushSide)>,
    /// The units that pass, by stable id, which a walker that passes passes through: those in a
    /// gather loop and those of a passing layer.
    passers: Vec<StableId>,
    /// The units that stand idle, by stable id, with their teams and the goals they arrived at:
    /// those a walker that may move them moves aside, and those a walker bound for the same goal
    /// stops against.
    idle: Vec<Idle>,
    /// The index of the units that stand and do not pass, for a walker that passes, as the last
    /// tick with a unit that passes left it.
    apart: BodyIndex,
    still_apart: Vec<IndexedBody>,
    /// The bodies of the units that walk, by layer, which a stuck walker searches for those it
    /// touches, and the buffer they are read into.
    walking: BodyGrid<BodyLayers, StableId>,
    moving: Vec<Indexed<BodyLayers, StableId>>,
    /// The bodies of the units of a team that step aside, at the places they walk to, by layer
    /// and team, which no other friend that steps aside takes, and the buffer they are read into.
    asides: BodyGrid<AsideKey, StableId>,
    aside_bodies: Vec<Indexed<AsideKey, StableId>>,
    /// The places the friends that stepped aside this tick took, which no later one takes.
    taken: Vec<Indexed<AsideKey, StableId>>,
    /// The units that block the walker that steers now.
    blockers: Vec<IndexedBody>,
    /// The widest bound of a unit that stands, which a search for the personal spaces round a
    /// point reaches past.
    widest: Num,
    /// The short route of the walker that steers now.
    short: PlannedLegs,
    /// Which units a walker of a team may move, the mode's as the tick read it.
    moves: Moves,
}

/// A walker that may steer this tick: its unit, where it stands, the way it goes, as its brake
/// reads it, if any, its team, if any, its gait and whether its route goes through its team's
/// units, which say which idle friends it moves aside, its step, its kind, its layers, whether
/// walkers keep it back, whether it passes through the others that pass, its route's goal, the unit
/// it passes through, if any, the one its walk goes into or the container that let it out, how deep
/// its walk is in a chain of steps aside, the crush of its type, if any, and how many waypoints
/// ahead keep its layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Steered {
    pub id: StableId,
    pub position: Vec3,
    pub(crate) way: Option<Direction<2>>,
    pub(crate) team: Option<Team>,
    pub(crate) gait: Gait,
    pub(crate) through: bool,
    pub(crate) step: Num,
    pub(crate) walker: Walker,
    pub(crate) layers: BodyLayers,
    pub(crate) stuck: bool,
    pub(crate) passing: bool,
    pub(crate) goal: Vec3,
    pub(crate) ignores: Option<StableId>,
    pub(crate) depth: AsideDepth,
    pub(crate) crush: Option<Filter>,
    /// How many of the waypoints ahead end legs on its layer: a short route stays on it.
    pub(crate) on_layer: usize,
}

/// A unit that stands idle, of a team: its stable id, its team, its gait and the goal it arrived
/// at, if any.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Idle {
    id: StableId,
    team: Team,
    gait: Gait,
    arrived: Option<Vec3>,
}

/// A unit of `team` that steps aside, its body at the place it walks to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AsidePlace {
    pub(crate) body: IndexedBody,
    pub(crate) team: Team,
}

impl AsidePlace {
    /// It as the grid of the places keeps it.
    const fn indexed(self) -> Indexed<AsideKey, StableId> {
        Indexed {
            id: self.body.id,
            key: AsideKey {
                layer: self.body.layers.own(),
                team: self.team,
            },
            body: Placed::new(self.body.position, self.body.shape),
        }
    }
}

/// The layer and the team of the place a unit of a team steps aside to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct AsideKey {
    layer: Layer,
    team: Team,
}

/// A unit that would move an idle friend aside: its team, if any, its gait, and whether its team's
/// units block its way, as its route goes through them or it is stuck, so it may move one its gait
/// may not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MovedBy {
    pub(crate) team: Option<Team>,
    pub(crate) gait: Gait,
    pub(crate) blocked: bool,
}

/// A body of this tick as steering reads it: the unit's body where it stands, its team, its gait,
/// whether the unit walks this tick, whether it passes, the goal it arrived at, its
/// tags, as a crusher reads them, and whether it stands idle: a unit that walks by a destination,
/// with none, nothing under way, no target and no work that holds it, which a destination may
/// move aside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TickBody {
    pub(crate) body: IndexedBody,
    pub(crate) team: Option<Team>,
    pub(crate) gait: Gait,
    pub(crate) walks: bool,
    pub(crate) passes: bool,
    pub(crate) idle: bool,
    pub(crate) arrived: Option<Vec3>,
    pub(crate) tags: TagSet,
}

/// A unit that steps aside for a walker, the walker, the point it steps to off the walker's way,
/// how deep the walker's walk is, the points of the walker's passage in the tick's buffer of them,
/// and the walker's radius.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Aside {
    pub(crate) id: StableId,
    pub(crate) by: StableId,
    pub(crate) to: Vec3,
    pub(crate) depth: AsideDepth,
    pub(crate) passage: Range<u32>,
    pub(crate) radius: Distance,
}

/// What a unit that steps aside makes of the idle friends near it: places it may pass through
/// and end on, as each it may move steps aside in turn for its walk; or blockers, as its walk is
/// too deep to move them (04-capabilities/navigation.md, A friend yields through the friends that
/// yield).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Friends {
    Pass(MovedBy),
    Block,
}

/// What a unit that steps aside makes of the friends near it that it does not pass through:
/// walls, or cells it crosses at a price and ends on none of, as its search with them as walls
/// found no place (04-capabilities/navigation.md, A friend yields across the friends it may not
/// move).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unmoved {
    Wall,
    Cross,
}

/// A short route a walker takes: in place of the next `skipped` waypoints of its route, and
/// whether it ends on the goal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Detour {
    pub(crate) skipped: usize,
    pub(crate) reached: bool,
}

impl Steering {
    /// The cells a short route's window reaches from the walker's along each axis: room to go
    /// round a unit some cells wide on either side, in a search of at most 17 × 17 cells.
    pub(crate) const WINDOW: usize = 8;

    /// The cells a friend's search for a place to step aside to reaches from its cell along each
    /// axis: as many as the walker's passage reaches from the walker, its window and a reach past
    /// it, so the search of a friend in a corridor reaches the room past the corridor's end that
    /// the short route's window misses (04-capabilities/navigation.md, A friend yields through the
    /// friends that yield).
    pub(crate) const YIELD_WINDOW: usize = 2 * Self::WINDOW;

    /// How far a short route's window reaches from the walker's cell along each axis on `grid`.
    pub(crate) fn reach(grid: &PathingGrid) -> Num {
        Self::cells(grid, Self::WINDOW)
    }

    /// The length of `count` cells of `grid`.
    fn cells(grid: &PathingGrid, count: usize) -> Num {
        grid.cell() * i64::try_from(count).expect("a small window")
    }

    /// Reads this tick's `bodies`, in one pass: those of the units that stand into an index, and
    /// those of the units that walk into a grid; the units that pass, whose standing bodies a
    /// second index leaves out.
    pub(crate) fn read(&mut self, moves: Moves, bodies: impl IntoIterator<Item = TickBody>) {
        self.moves = moves;
        self.still.clear();
        self.still_sides.clear();
        self.moving.clear();
        self.passers.clear();
        self.idle.clear();
        self.widest = Num::ZERO;
        for TickBody {
            body,
            team,
            gait,
            walks,
            passes,
            idle,
            arrived,
            tags,
        } in bodies
        {
            if walks {
                self.moving.push(Indexed {
                    id: body.id,
                    key: body.layers,
                    body: Placed::new(body.position, body.shape),
                });
            } else {
                self.widest = self.widest.max(body.shape.bound());
                self.still.push(body);
                self.still_sides
                    .push((body.id, CrushSide::crushed(team, tags)));
            }
            if passes {
                self.passers.push(body.id);
            }
            if let Some(team) = team.filter(|_| idle && !walks && !passes) {
                self.idle.push(Idle {
                    id: body.id,
                    team,
                    gait,
                    arrived,
                });
            }
        }
        self.idle.sort_unstable_by_key(|idle| idle.id);
        self.still.sort_unstable_by_key(|body| body.id);
        self.still_sides.sort_unstable_by_key(|&(id, _)| id);
        self.standing.update(&self.still);
        self.walking.rebuild(self.moving.iter().copied());
        self.passers.sort_unstable();
        if self.passers.is_empty() {
            return;
        }
        let passers = &self.passers;
        self.still_apart.clear();
        self.still_apart.extend(
            self.still
                .iter()
                .filter(|body| passers.binary_search(&body.id).is_err()),
        );
        self.apart.update(&self.still_apart);
    }

    /// Puts in `passages` the points of the way `steered` passes, which a friend that steps aside
    /// clears: where it stands, then the waypoints of `ahead` its window round it holds, then,
    /// past them, the point `reach` along the leg that leaves the window.
    pub(crate) fn passage(
        grid: &PathingGrid,
        steered: &Steered,
        ahead: &[Vec3],
        passages: &mut Vec<Vec3>,
    ) {
        let at = steered.position;
        let clearance = grid.clearance(steered.walker);
        let cells = clearance.grid();
        let window = Window::around(cells, cells.nearest_cell(at), Self::WINDOW);
        passages.push(at);
        let mut from = at;
        for &point in ahead {
            let cell = cells.nearest_cell(point);
            if !window.contains(cell % cells.columns(), cell / cells.columns()) {
                passages.push(from.step_toward(point, Self::reach(grid)));
                return;
            }
            passages.push(point);
            from = point;
        }
    }

    /// Puts in `asides` each unit that stands idle on the next stretch of `steered`'s way, toward
    /// `ahead` and at most `reach` long, and that the mode lets the walker move, with the point it
    /// steps to: off the walker's way, on the side it stands on, or to the walker's left when it
    /// stands on the way, as walkers pass on the right, until it clears the walker's body, as Zero
    /// Hour's pathfinder moves the allies off a new path and OpenRA nudges an idle friend that
    /// blocks a move (04-capabilities/navigation.md, An idle friend steps aside), with how deep
    /// the walker's walk is, and `passage`, the walker's points in the tick's buffer, which its
    /// place clears. One whose side clears the walker already stays, a walk as deep as
    /// `AsideDepth::MOST` moves none (04-capabilities/navigation.md, An idle friend steps aside),
    /// and the unit the walk goes into stays, as the walker passes through it
    /// (04-capabilities/navigation.md, A walker passes through the unit it walks into).
    pub(crate) fn asides(
        &self,
        steered: &Steered,
        (ahead, reach): (Vec3, Num),
        passage: &Range<u32>,
        asides: &mut Vec<Aside>,
    ) {
        let Steered {
            position: at,
            walker,
            depth,
            ..
        } = *steered;
        if !depth.clears() {
            return;
        }
        let way = at.ground_offset(ahead);
        let Some(forward) = way.normalized() else {
            return;
        };
        let stretch = way.length().min(reach);
        let left = Vec3::new(-forward.z, Num::ZERO, forward.x);
        let standing = &self.standing;
        let idle = &self.idle;
        standing.near(walker.layer, at, stretch + walker.radius.get(), |body| {
            if steered.ignores == Some(body.id) {
                return;
            }
            let clear = walker.radius.get() + body.shape.bound();
            // One that arrived at the walker's goal is of the crowd there, which the walker
            // stops against (04-capabilities/navigation.md, A crowded goal ends the walk).
            let moved = movable(idle, self.moves, steered.moved_by(), body.id)
                .is_some_and(|idle| idle.arrived != Some(steered.goal));
            if !moved {
                return;
            }
            // One behind the walker, beside it, or past the stretch is not in its way.
            let off_walker = at.ground_offset(body.position);
            let along = off_walker.dot(forward);
            if along <= Num::ZERO || along >= stretch + clear {
                return;
            }
            let side = off_walker.dot(left);
            let (toward, off) = if side < Num::ZERO {
                (-left, -side)
            } else {
                (left, side)
            };
            if off >= clear {
                return;
            }
            asides.push(Aside {
                id: body.id,
                by: steered.id,
                to: body.position + toward * (clear - off),
                depth,
                passage: passage.clone(),
                radius: walker.radius,
            });
        });
    }

    /// Whether `steered` touches a unit of its team that stands idle, arrived at its goal, nearer
    /// the goal than it: one of the crowd there, so it has arrived too, as the A* Pathfinding
    /// Project stops a unit whose crowded goal it cannot reach (04-capabilities/navigation.md, A
    /// crowded goal ends the walk).
    pub(crate) fn packed(&self, steered: &Steered) -> bool {
        let Steered {
            position: at,
            team: Some(team),
            step,
            walker,
            goal,
            ..
        } = *steered
        else {
            return false;
        };
        let standing = &self.standing;
        let idle = &self.idle;
        let off = at.ground_offset(goal).length_squared_bits();
        let mut packed = false;
        standing.near(walker.layer, at, walker.radius.get() + step, |body| {
            if steered.ignores == Some(body.id) {
                return;
            }
            let crowd = idle
                .binary_search_by_key(&body.id, |idle| idle.id)
                .is_ok_and(|place| idle[place].team == team && idle[place].arrived == Some(goal));
            let touches = body
                .position
                .within_ground(at, walker.radius.get() + body.shape.bound() + step);
            packed |=
                crowd && touches && body.position.ground_offset(goal).length_squared_bits() < off;
        });
        packed
    }

    /// Whether `waypoint`, the last of `steered`'s route, lies within reach of a unit that stands,
    /// where `steered` stands too: within the two radii and the walker's step of it, as near as the
    /// walker's brake lets it come, so it has arrived, as the A* Pathfinding Project stops a unit
    /// whose destination is crowded (04-capabilities/navigation.md, A walker stuck by a crowded
    /// goal has arrived; 04-capabilities/navigation.md, No personal space between walkers). The
    /// unit the walk goes into crowds nothing, as the walker passes through it
    /// (04-capabilities/navigation.md, A walker passes through the unit it walks into).
    pub(crate) fn crowded(&self, steered: &Steered, waypoint: Vec3) -> bool {
        let Steered {
            position: at,
            walker,
            step,
            ignores,
            ..
        } = *steered;
        let standing = &self.standing;
        let own = walker.radius.get() + step;
        let mut crowded = false;
        standing.near(walker.layer, at, own + self.widest, |body| {
            if ignores == Some(body.id) {
                return;
            }
            let reach = own + body.shape.bound();
            let inside = |point: Vec3| {
                point.ground().distance_order(body.position.ground(), reach) != Ordering::Greater
            };
            crowded |= inside(at) && inside(waypoint);
        });
        crowded
    }

    /// Steers `steered` along `route`, which has a waypoint ahead, on `grid` round `statics`: the
    /// detour it takes, by `short`, if any. One whose next stretch, as far as its window reaches,
    /// would overlap a unit of its layer that stands plans a short route in the window, with the
    /// units that stand there as blockers; so does one that is stuck, which marks as blockers
    /// the walkers that keep it back too. The short route goes to the last waypoint within the
    /// window, or to where the way leaves it, and the walker goes on from there; one that cannot
    /// end there keeps its route, and so does one that walkers keep back in its own cell. One that
    /// `planner` has no work left for this tick keeps its route.
    /// The unit its walk goes into blocks it nowhere (04-capabilities/navigation.md, A walker
    /// passes through the unit it walks into). A crusher's short route passes through the units
    /// that stand which it crushes, as `relations` say how their teams regard its own
    /// (04-capabilities/navigation.md, A crusher's short route passes what it crushes).
    pub(crate) fn steer(
        &mut self,
        (planner, budget): (&mut RoutePlanner, &mut RouteBudget),
        (grid, statics, relations): (&PathingGrid, &BodyIndex, &Relations),
        steered: &Steered,
        ahead: &[Vec3],
    ) -> Option<Detour> {
        let Steered {
            id,
            position: at,
            step,
            walker,
            stuck,
            passing,
            ignores,
            ..
        } = *steered;
        let standing = if passing && !self.passers.is_empty() {
            &self.apart
        } else {
            &self.standing
        };
        // A walk that may move the idle friends on its way walks through them, as each steps
        // aside for it, as Zero Hour's pathfinder moves the allies off a path that goes through
        // them, and into the crowd at its goal, which it stops against as it touches one
        // (04-capabilities/navigation.md, A walker walks through the friends it moves aside).
        let passes = steered.depth.clears();
        let (idle, moves, sides) = (&self.idle, self.moves, &self.still_sides);
        let crusher = CrushSide {
            team: steered.team,
            crush: steered.crush,
            tags: TagSet::NONE,
            walks: true,
        };
        let crushes = |id: StableId| {
            steered.crush.is_some()
                && sides
                    .binary_search_by_key(&id, |&(id, _)| id)
                    .is_ok_and(|at| crusher.crushes(sides[at].1, relations))
        };
        let blocks = |body: &IndexedBody| {
            ignores != Some(body.id)
                && !(passes && movable(idle, moves, steered.moved_by(), body.id).is_some())
                && !crushes(body.id)
        };
        let reach = Self::reach(grid);
        let look = at.step_toward(ahead[0], reach);
        let blocked = standing
            .blocks_where(Segment::new(at, look), walker, blocks)
            .blocked;
        if (!stuck && !blocked) || budget.is_spent() {
            return None;
        }
        let clearance = grid.clearance(walker);
        let cells = clearance.grid();
        let window = Window::around(cells, cells.nearest_cell(at), Self::WINDOW);
        let inside = |position: &Vec3| {
            let cell = cells.nearest_cell(*position);
            window.contains(cell % cells.columns(), cell / cells.columns())
        };
        let within = ahead
            .iter()
            .take(steered.on_layer)
            .take_while(|position| inside(position))
            .count();
        let (goal, skipped) = match within {
            0 => (look, 0),
            _ => (ahead[within - 1], within),
        };
        let last = skipped == ahead.len();
        self.blockers.clear();
        // The window's centers lie up to its half and half a cell from `at` along each axis, and
        // a body blocks one it comes closer to than the two radii.
        let half_cell = grid.cell() / 2;
        let near = reach + half_cell + walker.radius.get();
        standing.near(walker.layer, at, near, |body| {
            if blocks(body) {
                self.blockers.push(*body);
            }
        });
        // Whether walkers keep this one back, none of them the walker it steps aside for.
        let mut waits_for = None;
        if stuck {
            // A walker that keeps this one back, touching it within the cone of its way, as Zero
            // Hour's `blockedBy` takes it, blocks its short route where it stands; one behind it
            // keeps it back from nothing; one that meets it head on steps aside, which its brake
            // sees (04-capabilities/navigation.md, A stuck walker waits for the walkers that keep
            // it back; 04-capabilities/navigation.md, A head-on block steps the lower priority
            // aside).
            let way = steered.way;
            let passers = &self.passers;
            self.walking
                .visit_near(at, walker.radius.get() + step, |other| {
                    let reach = walker.radius.get() + other.body.shape.bound();
                    let touching = other.body.position.within_ground(at, reach + step);
                    let passes = passing && passers.binary_search(&other.id).is_ok();
                    let ahead = way.as_ref().is_some_and(|way| {
                        Bearing::of(way, at.ground_offset_bits(other.body.position)).in_cone()
                    });
                    if other.id == id
                        || ignores == Some(other.id)
                        || !touching
                        || !ahead
                        || !other.key.meets(steered.layers)
                        || passes
                    {
                        return ControlFlow::Continue(());
                    }
                    // A step aside waits for the walkers it clears its way of, never for the one
                    // it steps aside for, which waits on it.
                    let yielded_to = steered.depth.by() == Some(other.id);
                    waits_for = Some(waits_for.unwrap_or(true) && !yielded_to);
                    self.blockers.push(IndexedBody {
                        id: other.id,
                        position: other.body.position,
                        shape: other.body.shape,
                        layers: other.key,
                        opening: BodyOpening::NONE,
                    });
                    ControlFlow::Continue(())
                });
        }
        let walkable = Walkable {
            clearance,
            statics,
            short: Some(Short {
                window,
                blockers: &self.blockers,
                crossed: &[],
            }),
            crowd: None,
            twin: None,
            ignores,
            area: None,
        };
        let outcome = planner.plan(walkable, at, goal, &mut self.short);
        budget.planned(outcome);
        // A plan with no cell to stand in would splice nothing in, and the walker would drop its
        // destination; it keeps its route, and steers again. So does one short of its goal that
        // ends in the walker's own cell while walkers keep it back, none the one it steps aside
        // for: it waits for them, as Zero Hour's blocked mover waits for an ally that moves, and
        // does not end its walk where it stands as they clear its way; its stuck asks bound the
        // wait (04-capabilities/navigation.md, A stuck walker waits for the walkers that keep it
        // back).
        let nowhere = (self.short.points().last())
            .is_some_and(|&end| cells.nearest_cell(end) == cells.nearest_cell(at));
        let waits = nowhere && waits_for == Some(true);
        let detour = Detour {
            skipped,
            reached: outcome.reached,
        };
        let splices = outcome.reached || (last && !waits);
        (!self.short.is_empty() && splices).then_some(detour)
    }

    /// Puts in `blockers` the units that stand near `body`, a unit of `team` that steps aside, as
    /// far as its yield window and its body reach on `grid`, but `body` itself and, as `friends`
    /// says, the idle friends it may pass through: the places it may not take; and, as `unmoved`
    /// says, those of its team in `crossed` in place of `blockers`, crossed at a price, as Zero
    /// Hour's flood off a path crosses the cells its allies that stand hold and ends on none
    /// (04-capabilities/navigation.md, A friend yields across the friends it may not move).
    pub(crate) fn standing_near(
        &self,
        grid: &PathingGrid,
        (body, team): (IndexedBody, Team),
        (friends, unmoved): (Friends, Unmoved),
        (blockers, crossed): (&mut Vec<IndexedBody>, &mut Vec<IndexedBody>),
    ) {
        let standing = &self.standing;
        let window = Self::cells(grid, Self::YIELD_WINDOW);
        let near = window + grid.cell() / 2 + body.shape.bound();
        let passes = |other: &IndexedBody| match friends {
            Friends::Pass(by) => movable(&self.idle, self.moves, by, other.id).is_some(),
            Friends::Block => false,
        };
        let sides = &self.still_sides;
        let ours = |other: &IndexedBody| {
            let at = sides.binary_search_by_key(&other.id, |&(id, _)| id);
            unmoved == Unmoved::Cross && at.is_ok_and(|at| sides[at].1.team == Some(team))
        };
        blockers.clear();
        crossed.clear();
        standing.near(body.layers.own(), body.position, near, |other| {
            if other.id == body.id || passes(other) {
                return;
            }
            if ours(other) {
                crossed.push(*other);
            } else {
                blockers.push(*other);
            }
        });
    }

    /// Puts in `places` the places near `body`, a unit of `team` that steps aside for the walker
    /// `by`, as far as its yield window and its body reach on `grid`, on its layer or `twin`, the
    /// layer of its twin across the decks, that the other units of its team that step aside walk
    /// to, `by`'s apart, whose passage it clears, and that the friends that stepped aside before
    /// it this tick took: the places it may not end on, each on its layer.
    pub(crate) fn asides_near(
        &self,
        grid: &PathingGrid,
        (body, twin): (IndexedBody, Option<Layer>),
        team: Team,
        by: StableId,
        places: &mut Vec<IndexedBody>,
    ) {
        let holds = |key: AsideKey| {
            key.team == team && (key.layer == body.layers.own() || Some(key.layer) == twin)
        };
        let near = Self::cells(grid, Self::YIELD_WINDOW) + grid.cell() / 2 + body.shape.bound();
        let of = |place: &Indexed<AsideKey, StableId>| IndexedBody {
            id: place.id,
            position: place.body.position,
            shape: place.body.shape,
            layers: place.key.layer.into(),
            opening: BodyOpening::NONE,
        };
        places.clear();
        self.asides.visit_near(body.position, near, |place| {
            if holds(place.key) && place.id != body.id && place.id != by {
                places.push(of(place));
            }
            ControlFlow::Continue(())
        });
        places.extend(self.taken.iter().filter(|place| holds(place.key)).map(of));
    }

    /// Reads this tick's `places`, those the units that step aside walk to unbraked, which no
    /// other friend that steps aside takes.
    pub(crate) fn read_asides(&mut self, places: impl IntoIterator<Item = AsidePlace>) {
        self.taken.clear();
        self.aside_bodies.clear();
        self.aside_bodies
            .extend(places.into_iter().map(AsidePlace::indexed));
        self.asides.rebuild(self.aside_bodies.iter().copied());
    }

    /// Keeps `place`, that of a unit that steps aside this tick, which no friend that steps aside
    /// later this tick takes.
    pub(crate) fn take(&mut self, place: AsidePlace) {
        self.taken.push(place.indexed());
    }

    /// The short route of the last detour.
    pub(crate) fn short(&self) -> &[Vec3] {
        self.short.points()
    }
}

impl Steered {
    /// It, as a unit that would move an idle friend aside.
    pub(crate) const fn moved_by(self) -> MovedBy {
        MovedBy {
            team: self.team,
            gait: self.gait,
            blocked: self.through || self.stuck,
        }
    }
}

/// The idle unit `id` of `idle`, if a walker `by` may move it, as `moves` says of its team, and its
/// gait of the unit's but when its route goes through its team's units or it is stuck
/// (04-capabilities/navigation.md, A walker that steps moves no unit that drives aside).
fn movable(idle: &[Idle], moves: Moves, by: MovedBy, id: StableId) -> Option<Idle> {
    let at = idle.binary_search_by_key(&id, |idle| idle.id).ok()?;
    Some(idle[at]).filter(|idle| {
        moves.may_move(by.team, Some(idle.team)) && (by.blocked || by.gait.moves(idle.gait))
    })
}

#[cfg(feature = "internals")]
pub(crate) mod bench;

#[cfg(test)]
mod tests;
