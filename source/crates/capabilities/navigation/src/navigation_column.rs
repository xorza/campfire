use std::cell::RefCell;
use std::ops::ControlFlow;

use bevy_ecs::query::{Has, ROQueryItem};
use bevy_ecs::world::World;
use campfire_geometry::{BodyGrid, GridOrder, GridSearch, Indexed, Placed, Shape};
use campfire_math::{Distance, Num, Vec3};
use campfire_script::{AnyKeptRows, Checked, KeptRows, MaybeName, RowFill, Unit, View, ViewColumn};
use campfire_sim::StableId;
use campfire_units::{Body, Layer, MoveStep, WallBook};
use campfire_values::{PathId, Team};
use campfire_visibility::DataKind;

use crate::body_index::IndexedBody;
use crate::on_path::OnPath;
use crate::pathing_grid::PathingGrid;
use crate::search_flood::SearchFlood;
use crate::walled_cells::WalledCells;
use crate::way_flood::WayFlood;

/// The parts of a unit navigation reads into its row: the path it is on, whether it walks, and
/// its body, for its layer.
pub(crate) type RowReads = (
    Option<&'static OnPath>,
    Has<MoveStep>,
    Option<&'static Body>,
);

/// What navigation adds to the script view, a row each: the path each unit walks or stands on,
/// whether it walks, as a unit with a step does, and the layer it moves on; the map's walls,
/// which a body tests its room against; and the pathing grid's walled cells, which a search for
/// room keeps a way through, none in a match with no pathing grid.
#[derive(Debug, Default)]
pub struct NavigationColumn {
    rows: KeptRows<Vec<NavigationRow>>,
    walls: WallBook,
    cells: Option<WalledCells>,
    standing: RefCell<StandingBodies>,
    /// What the last search for room found of its grid and of the pathing grid's cells round it,
    /// kept for their buffers.
    flood: RefCell<SearchFlood>,
    way: RefCell<WayFlood>,
}

/// The bodies of the living units of the view that stand, by row, which a test of room indexes
/// once after each read, and the buffer it gathers them in.
#[derive(Debug, Default)]
struct StandingBodies {
    grid: BodyGrid<usize, StableId>,
    built: bool,
    gathered: Vec<Indexed<usize, StableId>>,
}

/// A body of `shape` on `layer` that would stand at `position`, and how far clear of each other
/// body and wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomAsk {
    pub position: Vec3,
    pub shape: Shape,
    pub layer: Layer,
    pub gap: Num,
}

/// A search for room for a body of `shape` on `layer` on the points of `grid`, each a gap of the
/// grid clear of each other body and wall, of a unit that walks when `walks`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomSearch {
    pub grid: GridSearch,
    pub shape: Shape,
    pub layer: Layer,
    pub walks: bool,
}

/// A body a call spawns, and whether its unit walks: one that does not stands, and blocks the
/// pathing grid's cells as it spawns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpawningBody {
    pub body: IndexedBody,
    pub walks: bool,
}

/// A unit's row of the navigation column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct NavigationRow {
    path: Option<PathId>,
    walks: bool,
    layer: Layer,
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
    /// Adds the row of a unit on `path`, which walks when `walks`, on `layer`.
    fn push(&mut self, path: Option<PathId>, walks: bool, layer: Layer) {
        self.rows
            .now_mut()
            .push(NavigationRow { path, walks, layer });
    }

    /// Whether `ask`'s shape has room at its position, as `view` read the match: within the
    /// bounds, and grown by its gap, clear of the walls of its layer, of the living units of its
    /// layer that stand, and of `spawning`, the bodies the call already spawns; with no
    /// navigation, of the bounds and `spawning` alone (04-capabilities/navigation.md, Every body
    /// is tested for room).
    pub fn room_for(view: &View, ask: RoomAsk, spawning: &[SpawningBody]) -> bool {
        let RoomAsk {
            position,
            shape,
            layer,
            gap,
        } = ask;
        if !view.bounds().holds(position, &shape) {
            return false;
        }
        let Some(grown) = Distance::new(gap).and_then(|gap| shape.grown(gap)) else {
            return false;
        };
        let placed = Placed::new(position, grown);
        let clear_of_spawning = spawning
            .iter()
            .filter(|other| other.body.layer == layer)
            .all(|other| !other.body.overlaps(placed));
        if !clear_of_spawning {
            return false;
        }
        let room = view.column(|column: &Self| {
            if column.walls.overlaps(placed, layer) {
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
    /// for a body that stands, leave each cell of the pathing grid round the search that the
    /// widest walker of its layer reached still reached, as `WayFlood` floods them; of those that
    /// connect when none keeps that way; of any room when none connects; none when no point has
    /// room (04-capabilities/navigation.md, A script finds room near a point;
    /// 04-capabilities/navigation.md, A room near a point connects; 04-capabilities/navigation.md,
    /// A base keeps a way for its widest walker).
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
            };
            Self::room_for(view, ask, spawning)
        };
        // Out of their cells while they run, as `room` reads the column too; a view with no
        // navigation searches with floods of the call's own.
        let mut flood = view
            .column(|column: &Self| column.flood.take())
            .unwrap_or_default();
        let mut way = view
            .column(|column: &Self| column.way.take())
            .unwrap_or_default();
        flood.begin(grid);
        let floods_way = view
            .column(|column: &Self| column.begin_way(view, &mut way, search, spawning))
            .unwrap_or(false);
        let mut keeps_way = |position| !floods_way || way.keeps_way(Placed::new(position, shape));
        let found = grid
            .nearest(order, |position| {
                flood.connects(grid, position, room) && keeps_way(position)
            })
            .or_else(|| grid.nearest(order, |position| flood.connects(grid, position, room)))
            .or_else(|| grid.nearest(order, |position| flood.has_room(grid, position)));
        let _ = view.column(|column: &Self| {
            column.flood.replace(flood);
            column.way.replace(way);
        });
        found
    }

    /// Begins `way`'s flood of the pathing grid for `search`, for the widest walker of its layer,
    /// over the cells its body may block, with the walls, and the bodies of its layer that stand,
    /// of the units `view` read and of `spawning`; whether it began, as it does for a body that
    /// stands, in a match with a pathing grid and a kind of walker of its layer. A unit that walks,
    /// or has no body, blocks no cell.
    fn begin_way(
        &self,
        view: &View,
        way: &mut WayFlood,
        search: RoomSearch,
        spawning: &[SpawningBody],
    ) -> bool {
        if search.walks || search.shape == Shape::POINT {
            return false;
        }
        let Some(cells) = &self.cells else {
            return false;
        };
        let Some(walker) = cells.widest(search.layer) else {
            return false;
        };
        let grid = *cells.grid();
        let center = search.grid.position;
        let reach = search.grid.reach;
        let steps = i128::from(reach.gap().to_bits()) * i128::from(reach.steps());
        let extent = Num::saturating_from_bits(steps)
            .saturating_add(search.shape.bound())
            .saturating_add(walker.walker.radius.get());
        way.begin(grid, walker, center, extent);
        // The window reaches at most `side` from the center along each axis, its corner √2 ×
        // `side`, and a body blocks a cell only within the walker's radius, which `extent` holds:
        // a body past twice `side` blocks none of it.
        let side = extent
            .saturating_add(grid.cell())
            .saturating_add(grid.cell());
        let rows = self.rows.now();
        let mut standing = self.standing.borrow_mut();
        standing.build(view, rows);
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
            .filter(|spawned| !spawned.walks && spawned.body.layer == search.layer)
        {
            way.block(Placed::new(spawned.body.position, spawned.body.shape));
        }
        way.settle();
        true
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

    /// Whether unit `id`, which `view` read, walks; none does in a view with no navigation.
    pub(crate) fn walks(view: &View, id: StableId) -> bool {
        let Some(row) = view.row_index(id) else {
            return false;
        };
        let walks = view.column(|column: &Self| column.rows.now()[row].walks);
        walks.unwrap_or(false)
    }

    /// Fills a row of the script view with the path the unit walks or stands on, whether it walks,
    /// and its layer.
    pub(super) fn fill_row(
        (path, walks, body): ROQueryItem<'_, '_, RowReads>,
        fill: &mut RowFill<'_, Self>,
    ) {
        let path = path.map(|path| path.get());
        fill.column.push(path, walks, Body::layer_of(body));
    }
}
