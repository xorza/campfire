use std::hint::black_box;

use bevy::math::Vec2;
use campfire_measure::{Kind, Scale};
use criterion::Criterion;

use crate::view::minimap::minimap_material::ViewBox;
use crate::view::minimap::{Frame, MinimapGround};
use crate::view::view_dice::ViewDice;

/// The minimap's cells across, and the units on its map, as a large Zero Hour battle holds.
const SIDE: usize = 256;
const UNITS: usize = 500;

/// A minimap of `SIDE` cells over a map of 2,560 m, its terrain with no fog, `UNITS` units of two
/// teams, each a square of 2 cells, and a camera's view that leaves the map on two sides, the east
/// and the south, one corner 10⁶ m away, as a camera near level sees: `draw` writes its two layers,
/// as a tick of a change does; `pan` lays its view, as a frame whose camera moved does, which wrote
/// both layers and the view's outline before the view became its material's uniform.
pub(crate) fn draw(c: &mut Criterion) {
    let mut group = Kind::Atomic.group(c, "minimap", Scale::Sample);
    group.throughput(campfire_measure::elements(SIDE * SIDE));
    let ground = MinimapGround {
        side: SIDE,
        frame: Frame {
            corner: Vec2::ZERO,
            size: Vec2::splat(2560.0),
        },
        colors: vec![[90, 120, 60]; SIDE * SIDE],
    };
    let mut dice = ViewDice::new(1);
    let units: Vec<Vec2> = (0..UNITS)
        .map(|_| Vec2::new(dice.between(0.0, 2560.0), dice.between(0.0, 2560.0)))
        .collect();
    let teams = [[200, 40, 40], [40, 80, 220]];
    let corners = [
        Vec2::new(1800.0, 1900.0),
        Vec2::new(3200.0, 1700.0),
        Vec2::new(1e6, 1e6),
        Vec2::new(1700.0, 3300.0),
    ];
    let (mut terrain, mut overlay) = (vec![0; SIDE * SIDE * 4], vec![0; SIDE * SIDE * 4]);
    group.bench_function("draw", |b| {
        b.iter(|| {
            ground.terrain(&mut terrain, None);
            overlay.fill(0);
            for (at, &point) in units.iter().enumerate() {
                ground.unit(&mut overlay, point, 2, teams[at % 2]);
            }
            black_box((&terrain, &overlay));
        });
    });
    group.bench_function("pan", |b| {
        b.iter(|| black_box(ViewBox::of(ground.frame, SIDE, Some(black_box(corners)))));
    });
}
