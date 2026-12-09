use std::hint::black_box;

use bevy::math::Vec2;
use campfire_measure::{Kind, Scale};
use criterion::Criterion;

use crate::view::minimap::{Frame, MinimapGround, VIEW};
use crate::view::view_dice::ViewDice;

/// The minimap's cells across, and the units on its map, as a large Zero Hour battle holds.
const SIDE: usize = 256;
const UNITS: usize = 500;

/// One writing of a minimap of `SIDE` cells over a map of 2,560 m, as a frame whose camera moved
/// writes it: its terrain with no fog, `UNITS` units of two teams, each a square of 2 cells, and
/// a camera's view that leaves the map on two sides, the east and the south, one corner
/// 10⁶ m away, as a camera near level sees.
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
    let mut texels = vec![0; SIDE * SIDE * 4];
    group.bench_function("draw", |b| {
        b.iter(|| {
            ground.terrain(&mut texels, None);
            for (at, &point) in units.iter().enumerate() {
                ground.unit(&mut texels, point, 2, teams[at % 2]);
            }
            let frame = ground.frame;
            frame.outline(&mut texels, SIDE, black_box(corners), VIEW);
            black_box(&texels);
        });
    });
}
