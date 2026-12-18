use std::cell::RefCell;
use std::ops::ControlFlow;

use bevy_ecs::query::{Has, ROQueryItem};
use bevy_ecs::world::World;
use campfire_geometry::{BodyGrid, GridOrder, GridSearch, Indexed, Placed, Shape};
use campfire_math::{Distance, Num, Vec3};
use campfire_script::{AnyKeptRows, Checked, KeptRows, MaybeName, RowFill, Unit, View, ViewColumn};
use campfire_sim::StableId;
use campfire_units::{Body, Destination, Layer, MoveStep, Surfaces, WallBook};
use campfire_values::{PathId, Team};
use campfire_visibility::DataKind;

use crate::deck_book::DeckLayer;
use crate::on_path::OnPath;
use crate::pathing_grid::PathingGrid;
use crate::search_flood::SearchFlood;
use crate::walker::Walker;
use crate::walled_cells::WalledCells;
use crate::way_flood::WayFlood;

/// The parts of a unit navigation reads into its row: the path it is on, whether it walks, its
/// body, for its layer, and where it walks to.
pub(crate) type RowReads = (
    Option<&'static OnPath>,
    Has<MoveStep>,
    Option<&'static Body>,
    Option<&'static Destination>,
);

/// What navigation adds to the script view, a row each: the path each unit walks or stands on,
/// whether it walks, as a unit with a step does, the layer it moves on, and whether it has
/// somewhere to walk to; the map's walls,
/// which a body tests its room against; and the pathing grid's walled cells, which a search for
/// room keeps a way through, none in a match with no pathing grid.
#[derive(Debug, Default)]
pub struct NavigationColumn {
    rows: KeptRows<Vec<NavigationRow>>,
    walls: WallBook,
    /// The deck layer with its living decks, as the pathing grid holds them.
    decks: Option<DeckLayer>,
    cells: Option<WalledCells>,
    standing: RefCell<StandingBodies>,
    /// What the last search for room found of its grid and of the pathing grid's cells round it,
    /// kept for their buffers.
    flood: RefCell<SearchFlood>,
    /// A flood of the pathing grid for each room of a kind of walker of the search's layer.
    ways: RefCell<Vec<WayFlood>>,
}

/// What a search for room asks of its floods of the pathing grid at a point: nothing, that a body
/// that stands there keeps the way of each of the first floods, or that a walker there stands
/// where the first flood, its own kind's, reaches.
#[derive(Debug, Clone, Copy)]
enum WayTest {
    None,
    Keeps(usize),
    Reaches,
}

/// The bodies of the living units of the view that stand, by row, which a test of room indexes
/// once after each read, and the buffer it gathers them in.
#[derive(Debug, Default)]
struct StandingBodies {
    grid: BodyGrid<usize, StableId>,
    built: bool,
    gathered: Vec<Indexed<usize, StableId>>,
}

/// A body of `shape` on `layer` that would stand at `position`, how far clear of each other body
/// and wall, and, for a unit that walks, its kind of walker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomAsk {
    pub position: Vec3,
    pub shape: Shape,
    pub layer: Layer,
    pub gap: Num,
    pub walker: Option<Walker>,
}

/// A search for room for a body of `shape` on `layer` on the points of `grid`, each a gap of the
/// grid clear of each other body and wall, of a unit that walks as `walker` when it walks, which
/// meets every body that stands, trampled or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomSearch {
    pub grid: GridSearch,
    pub shape: Shape,
    pub layer: Layer,
    pub walker: Option<Walker>,
}

/// A body a call spawns, where it stands, on `layer`, and whether its unit walks: one that does
/// not stands, and blocks the pathing grid's cells as it spawns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpawningBody {
    pub body: Placed,
    pub layer: Layer,
    pub walks: bool,
}

/// A unit's row of the navigation column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct NavigationRow {
    path: Option<PathId>,
    walks: bool,
    layer: Layer,
    goes: bool,
}

impl ViewColumn for NavigationColumn {
    fn kept(&self) -> &dyn AnyKeptRows {
        &self.rows
    }

    fn kept_mut(&mut self) -> &mut dyn AnyKeptRows {
        &mut self.rows
    }

    fn begin(&mut self, world: &World) -> bool {
        self.standing.get_mut().built = false;
        let walls = world.resource::<WallBook>();
        if !walls.same(&self.walls) {
            self.walls = walls.clone();
        }
        let decks = world
            .get_resource::<PathingGrid>()
            .and_then(PathingGrid::decks);
        if decks != self.decks.as_ref() {
            self.decks = decks.cloned();
        }
        match world.get_resource::<PathingGrid>() {
            Some(grid)
                if self
                    .cells
                    .as_ref()
                    .is_some_and(|cells| grid.shares_walls(cells)) => {}
            grid => self.cells = grid.map(PathingGrid::walled_cells),
        }
        false
    }

    /// None: it reads no team's sight.
    fn hides(&self, _: usize, _: Team) -> bool {
        false
    }
}

impl StandingBodies {
    /// Indexes the bodies of the living units of `view` that stand, as `rows` say, unless it did
    /// since the read began.
    fn build(&mut self, view: &View, rows: &[NavigationRow]) {
        if self.built {
            return;
        }
        self.gathered.clear();
        view.each_row(|place, row| {
            if !rows[place].walks && row.alive && row.shape != Shape::POINT {
                self.gathered.push(Indexed {
                    id: row.id,
                    key: place,
                    body: Placed::new(row.position, row.shape),
                });
            }
        });
        self.grid.rebuild(self.gathered.drain(..));
        self.built = true;
    }
}

impl NavigationColumn {
    /// Whether `ask`'s shape has room at its position, as `view` read the match: within the
    /// bounds, and grown by its gap, clear of the walls of its layer but those of the surfaces its
    /// walker moves on, of the living units of its layer that stand, and of `spawning`, the bodies
    /// the call already spawns; a walker that does not move on the first surface stands, too,
    /// only where its kind's walls leave its cell open, as those of no wall lie on the ground; with
    /// no navigation, of the bounds and `spawning` alone (04-capabilities/navigation.md, Every body
    /// is tested for room; 04-capabilities/navigation.md, A walker moves on its surfaces). A body
    /// of a deck's base over the deck asks on the deck's layer (04-capabilities/navigation.md, A
    /// goal over a deck is on it).
    pub fn room_for(view: &View, ask: RoomAsk, spawning: &[SpawningBody]) -> bool {
        let RoomAsk {
            position,
            shape,
            layer,
            gap,
            walker,
        } = ask;
        let layer = view
            .column(|column: &Self| {
                let decks = column.decks.as_ref();
                decks.map_or(layer, |decks| decks.layer_at(layer, position))
            })
            .unwrap_or(layer);
        if !view.bounds().holds(position, &shape) {
            return false;
        }
        let Some(grown) = Distance::new(gap).and_then(|gap| shape.grown(gap)) else {
            return false;
        };
        let placed = Placed::new(position, grown);
        let clear_of_spawning = spawning
            .iter()
            .filter(|other| other.layer == layer)
            .all(|other| !other.body.overlaps(placed));
        if !clear_of_spawning {
            return false;
        }
        let room = view.column(|column: &Self| {
            let surfaces = walker.map_or(Surfaces::NONE, |walker| walker.surfaces);
            if column.walls.overlaps(placed, layer, surfaces) {
                return false;
            }
            let off_ground = walker.filter(|walker| !walker.grounded());
            let kind = off_ground.zip(column.cells.as_ref());
            let kind = kind.and_then(|(walker, cells)| cells.room_of(walker));
            if kind.is_some_and(|walls| walls.walled_at(position)) {
                return false;
            }
            let rows = column.rows.now();
            let mut standing = column.standing.borrow_mut();
            standing.build(view, rows);
            let mut clear = true;
            standing
                .grid
                .visit_near(position, placed.shape.bound(), |entry| {
                    if rows[entry.key].layer == layer && placed.overlaps(entry.body) {
                        clear = false;
                        ControlFlow::Break(())
                    } else {
                        ControlFlow::Continue(())
                    }
                });
            clear
        });
        room.unwrap_or(true)
    }

    /// The nearest point of `search`'s grid, by `order`, where its shape has room as `room_for`
    /// tests it, with the grid's gap, against `view` and `spawning`: of those that connect, room by
    /// room a gap apart, to the edge of the search, so no body the call spawned encloses it, and,
    /// for a body that stands, leave each cell of the pathing grid round the search that each kind
    /// of walker of its layer reached still reached, as `WayFlood` floods them; of those that
    /// connect when none keeps that way; of any room when none connects; none when no point has
    /// room (04-capabilities/navigation.md, A script finds room near a point;
    /// 04-capabilities/navigation.md, A room near a point connects; 04-capabilities/navigation.md,
    /// A base keeps a way for each kind of walker).
    pub fn room_near(
        view: &View,
        order: &GridOrder,
        search: RoomSearch,
        spawning: &[SpawningBody],
    ) -> Option<Vec3> {
        let RoomSearch {
            grid, shape, layer, ..
        } = search;
        let room = |position| {
            let ask = RoomAsk {
                position,
                shape,
                layer,
                gap: grid.reach.gap(),
                walker: search.walker,
            };
            Self::room_for(view, ask, spawning)
        };
        // Out of their cells while they run, as `room` reads the column too; a view with no
        // navigation searches with floods of the call's own.
        let mut flood = view
            .column(|column: &Self| column.flood.take())
            .unwrap_or_default();
        let mut ways = view
            .column(|column: &Self| column.ways.take())
            .unwrap_or_default();
        flood.begin(grid);
        let test = view
            .column(|column: &Self| column.begin_ways(view, &mut ways, search, spawning))
            .unwrap_or(WayTest::None);
        let mut keeps_way = |position| match test {
            WayTest::None => true,
            WayTest::Keeps(floods) => {
                let body = Placed::new(position, shape);
                ways[..floods].iter_mut().all(|way| way.keeps_way(body))
            }
            WayTest::Reaches => ways[0].reaches(position),
        };
        let found = grid
            .nearest(order, |position| {
                flood.connects(grid, position, room) && keeps_way(position)
            })
            .or_else(|| grid.nearest(order, |position| flood.connects(grid, position, room)))
            .or_else(|| grid.nearest(order, |position| flood.has_room(grid, position)));
        let _ = view.column(|column: &Self| {
            column.flood.replace(flood);
            column.ways.replace(ways);
        });
        found
    }

    /// Begins in `ways` a flood of the pathing grid for `search`, over the cells its body may
    /// block, with the walls, and the bodies of its layer that stand, of the units `view` read and
    /// of `spawning`: for a body that stands, one for each room of a kind of walker of its layer,
    /// whose ways it keeps; for a walker, one of its own kind's room, which it stands where it
    /// reaches; none in a match with no pathing grid, or for a body that is a point, or a walker
    /// of no kind. A unit that walks, or has no body, blocks no cell.
    fn begin_ways(
        &self,
        view: &View,
        ways: &mut Vec<WayFlood>,
        search: RoomSearch,
        spawning: &[SpawningBody],
    ) -> WayTest {
        if search.shape == Shape::POINT {
            return WayTest::None;
        }
        let Some(cells) = &self.cells else {
            return WayTest::None;
        };
        // A walker floods its own kind's room alone.
        let own = match (search.walker, search.shape) {
            (None, _) => None,
            (Some(walker), Shape::Circle(radius)) => {
                let walker = Walker {
                    layer: search.layer,
                    radius: Distance::from(radius),
                    ..walker
                };
                let Some(own) = cells.room_of(walker) else {
                    return WayTest::None;
                };
                Some(own.room)
            }
            (Some(_), Shape::Box(_)) => return WayTest::None,
        };
        let rooms =
            (cells.rooms(search.layer)).filter(|walls| own.is_none_or(|own| walls.room == own));
        let center = search.grid.position;
        let reach = search.grid.reach;
        let steps = i128::from(reach.gap().to_bits()) * i128::from(reach.steps());
        let rows = self.rows.now();
        let mut standing = self.standing.borrow_mut();
        standing.build(view, rows);
        let mut floods = 0;
        for walker in rooms {
            if ways.len() == floods {
                ways.push(WayFlood::default());
            }
            let way = &mut ways[floods];
            floods += 1;
            let grid = *walker.room.lattice();
            let extent = Num::saturating_from_bits(steps)
                .saturating_add(search.shape.bound())
                .saturating_add(walker.room.margin());
            way.begin(walker, center, extent);
            // The window reaches at most `side` from the center along each axis, its corner √2 ×
            // `side`, and a body blocks a point only within the room's margin, which `extent`
            // holds: a body past twice `side` blocks none of it.
            let side = extent
                .saturating_add(grid.cell())
                .saturating_add(grid.cell());
            standing
                .grid
                .visit_near(center, side.saturating_add(side), |entry| {
                    if rows[entry.key].layer == search.layer {
                        way.block(entry.body);
                    }
                    ControlFlow::Continue(())
                });
            for spawned in spawning
                .iter()
                .filter(|spawned| !spawned.walks && spawned.layer == search.layer)
            {
                way.block(spawned.body);
            }
            way.settle();
        }
        match (search.walker, floods) {
            (_, 0) => WayTest::None,
            (Some(_), _) => WayTest::Reaches,
            (None, floods) => WayTest::Keeps(floods),
        }
    }

    /// `unit.path`: the name of the path `unit` walks or stands on, `()` with none, or in a view
    /// with no navigation.
    pub(crate) fn path(unit: &Unit) -> Checked<MaybeName<PathId>> {
        let view = unit.view();
        let row = unit.admit(DataKind::Prediction)?;
        let path = view.column(|column: &Self| column.rows.now()[row].path);
        Ok(MaybeName::from(
            path.flatten().map(|path| view.names().name(path)),
        ))
    }

    /// `unit.has_destination`: whether `unit` has somewhere to walk to, which it drops as it
    /// arrives or gives up, as Zero Hour's move state ends; false in a view with no navigation
    /// (04-capabilities/navigation.md, A script reads whether a unit walks somewhere).
    pub(crate) fn has_destination(unit: &Unit) -> Checked<bool> {
        let row = unit.admit(DataKind::Prediction)?;
        let goes = unit
            .view()
            .column(|column: &Self| column.rows.now()[row].goes);
        Ok(goes.unwrap_or(false))
    }

    /// Whether unit `id`, which `view` read, walks; none does in a view with no navigation.
    pub(crate) fn walks(view: &View, id: StableId) -> bool {
        let Some(row) = view.row_index(id) else {
            return false;
        };
        let walks = view.column(|column: &Self| column.rows.now()[row].walks);
        walks.unwrap_or(false)
    }

    /// Fills a row of the script view with the path the unit walks or stands on, whether it walks,
    /// its layer, and whether it has somewhere to walk to.
    pub(super) fn fill_row(
        (path, walks, body, destination): ROQueryItem<'_, '_, RowReads>,
        fill: &mut RowFill<'_, Self>,
    ) {
        fill.column.rows.now_mut().push(NavigationRow {
            path: path.map(|path| path.get()),
            walks,
            layer: Body::layer_of(body),
            goes: destination.is_some_and(|destination| destination.goal().is_some()),
        });
    }
}
