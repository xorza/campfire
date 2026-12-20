use bevy_ecs::entity_disabling::DefaultQueryFilters;
use bevy_ecs::system::SystemState;
use bevy_ecs::world::World;
use campfire_common::PlayerSlot;
use campfire_geometry::{Bounds, Grid};
use campfire_math::Num;

use super::*;
use crate::brush_map::BrushMap;
use crate::cell_bits::CellBits;
use crate::grid_looks::GridLooks;

#[test]
fn a_client_tells_a_point_by_its_players_cells_and_the_server_by_its_fog() {
    // A grid of 1 m cells over ±2 m, 16 cells; team 0's player sees the cell of (0.5, 0.5).
    let bounds = Bounds::new([Num::int(-2); 2], [Num::int(2); 2]).unwrap();
    let grid = Grid::new(Num::ONE, bounds).unwrap();
    let vision = VisionGrid {
        looks: GridLooks::Exact,
        brush: BrushMap::new(&grid, &[]),
        grid,
        teams: 2,
        shroud: false,
        neutral_in_fog: false,
    };
    let point = |x: i64| Vec3::new(Num::int(x) + Num::HALF, Num::ZERO, Num::HALF);
    let cell = vision.grid.cell_of(point(0)).unwrap();
    let mut cells = CellBits::empty(16);
    cells.set(&[1 << cell]);
    // A client holds its player's entity as the server sent it, which queries of no
    // `Allow<Unpredicted>` skip.
    let mut world = World::new();
    world.init_resource::<DefaultQueryFilters>();
    Unpredicted::register(&mut world);
    let player = (Player::new(PlayerSlot::new(0)), Team::new(0));
    world.spawn((player, SeenCells(cells), Unpredicted));
    let mut state = SystemState::<PointSight<'_, '_>>::new(&mut world);
    let points = state.get(&world).unwrap();
    let held =
        |team: u8, x: i64| ClientForm::sees_point(&points, &vision, point(x), Team::new(team));
    // Its own team's cell and no other; a team of no player the client holds, the server's to
    // tell.
    assert_eq!([held(0, 0), held(0, 1), held(1, 1)], [true, false, true]);
    // A match of no fog tests no point on the server.
    assert!(ServerForm::sees_point(
        &points,
        &vision,
        point(1),
        Team::new(0)
    ));
}
