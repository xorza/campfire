use std::num::NonZeroUsize;

use bevy::ecs::resource::Resource;
use bevy::math::{Rect, Vec2};
use campfire_client_files::{GroundQuad, Minimap, TerrainQuads};
use campfire_units::HeightGrid;

use crate::view::client_data::terrain_image::TerrainImage;
use crate::view::float_num::FloatNum;
use crate::view::minimap::{Frame, MinimapGround};

/// The map's whole ground as the minimap draws it from, kept so that a play area that moves draws
/// the part of it the match plays in (02-engine-core.md, The minimap is drawn from the terrain at
/// load): each cell of its height grid the one color its terrain shows at its center, darkened as
/// it lies below the map's highest.
#[derive(Resource, Debug, Clone, PartialEq)]
pub(crate) struct TerrainRaster {
    /// The minimap's cells across and down.
    side: usize,
    /// The corner of the least x and z.
    corner: Vec2,
    /// The side of a cell.
    cell: f32,
    columns: usize,
    rows: usize,
    colors: Vec<[u8; 3]>,
    /// The share of its light each cell keeps.
    lights: Vec<f32>,
}

/// What the minimap's terrain is composed of: the terrain's composed texture, its ground quads, and
/// the height grid they lie on.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TerrainSource<'t> {
    pub(crate) image: &'t TerrainImage,
    pub(crate) quads: &'t TerrainQuads,
    pub(crate) grid: &'t HeightGrid,
}

impl TerrainRaster {
    /// The ground of `terrain`, drawn by `look`: each cell darkened by `look`'s share as its first
    /// sample lies below the map's highest, as the release game darkens a radar cell by its height
    /// below the map's highest (`interpolateColorForHeight` called with the map's highest as its
    /// middle).
    pub(crate) fn of(terrain: TerrainSource<'_>, look: &Minimap) -> Self {
        let TerrainSource { image, quads, grid } = terrain;
        let samples = grid.samples();
        let [lowest, highest] = samples.iter().fold([u8::MAX, 0], |[low, high], &sample| {
            [low.min(sample), high.max(sample)]
        });
        let dark = f32::from(look.dark) / 100.0 / f32::from((highest - lowest).max(1));
        let columns = grid.columns() as usize;
        let rows = samples.len() / columns;
        let lights = samples
            .chunks_exact(columns)
            .take(rows - 1)
            .flat_map(|row| &row[..columns - 1])
            .map(|&sample| 1.0 - dark * f32::from(highest - sample))
            .collect();
        let center = |quad: &GroundQuad| image.texel(quad.uv.into_iter().sum::<Vec2>() / 4.0);
        Self {
            side: NonZeroUsize::from(look.cells).get(),
            corner: Vec2::from(grid.origin().map(FloatNum::float)),
            cell: grid.cell().float(),
            columns: columns - 1,
            rows: rows - 1,
            colors: quads.ground.iter().map(center).collect(),
            lights,
        }
    }

    /// The rectangle of the ground it holds.
    pub(super) fn extent(&self) -> Rect {
        let size = Vec2::new(self.columns as f32, self.rows as f32) * self.cell;
        Rect::from_corners(self.corner, self.corner + size)
    }

    /// The minimap of the part of the ground within `area`, or of all of it where `area` holds none:
    /// each cell the color of the ground under its center, averaged with the cells round it, then
    /// darkened as the ground there is.
    #[expect(
        clippy::cast_sign_loss,
        reason = "a color is cast once it stands at 0 or more"
    )]
    pub(super) fn lay(&self, area: Rect) -> MinimapGround {
        let side = self.side;
        let part = self.extent().intersect(area);
        let part = if part.is_empty() { self.extent() } else { part };
        let frame = Frame {
            corner: part.min,
            size: part.size(),
        };
        let under: Vec<usize> = (0..side * side)
            .map(|at| self.cell_under(frame.center(side, at)))
            .collect();
        let colors = (0..side * side)
            .map(|at| {
                let (column, row) = (at % side, at / side);
                let mut sum = [0_u32; 3];
                let mut count = 0;
                for near_row in row.saturating_sub(1)..=(row + 1).min(side - 1) {
                    for near in column.saturating_sub(1)..=(column + 1).min(side - 1) {
                        let color = self.colors[under[near_row * side + near]];
                        for (sum, channel) in sum.iter_mut().zip(color) {
                            *sum += u32::from(channel);
                        }
                        count += 1;
                    }
                }
                let light = self.lights[under[at]];
                sum.map(|sum| (sum as f32 / count as f32 * light).round() as u8)
            })
            .collect();
        MinimapGround {
            side,
            frame,
            colors,
        }
    }

    /// The cell of the height grid under `point`, the nearest one to a point past it.
    #[expect(
        clippy::cast_sign_loss,
        reason = "a place is cast once it is clamped at 0 or more"
    )]
    fn cell_under(&self, point: Vec2) -> usize {
        let at = (point - self.corner) / self.cell;
        let along = |at: f32, count: usize| (at.max(0.0) as usize).min(count - 1);
        along(at.y, self.rows) * self.columns + along(at.x, self.columns)
    }
}

#[cfg(test)]
mod tests {
    use bevy::math::UVec2;
    use campfire_math::Num;

    use super::*;

    #[test]
    fn a_cell_takes_the_color_under_it_darkened_by_its_ground_below_the_highest() {
        // A grid of 3 × 3 samples 10 m apart, its last two rows 100 m high, the first 0; a texture
        // of two texels, the west column's (200, 100, 50), the east's (100, 50, 10). The first row
        // of cells lies 100 m below the highest, so 60 % darker; the second keeps its light.
        let samples = [0, 0, 0, 100, 100, 100, 100, 100, 100].to_vec();
        let grid = HeightGrid::new([Num::ZERO; 2], Num::int(10), Num::ONE, 3, samples).unwrap();
        let texels = [[200, 100, 50, 255], [100, 50, 10, 255]].concat();
        let image = TerrainImage::of_texels(UVec2::new(2, 1), texels);
        let quad = |at: f32| GroundQuad {
            uv: [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y].map(|corner| corner + at * Vec2::X),
            flip: false,
        };
        let quads = TerrainQuads {
            columns: 3,
            ground: vec![quad(0.0), quad(1.0), quad(0.0), quad(1.0)],
            overlays: Vec::new(),
        };
        let look = Minimap {
            cells: std::num::NonZeroU16::new(2).unwrap(),
            ..Minimap::default()
        };
        let terrain = TerrainSource {
            image: &image,
            quads: &quads,
            grid: &grid,
        };
        let raster = TerrainRaster::of(terrain, &look);
        let area =
            |x: f32, z: f32, far_x: f32, far_z: f32| raster.lay(Rect::new(x, z, far_x, far_z));
        // Over all 20 m, each cell is averaged with the three others: (150, 75, 30), and 40 % of it.
        let (lit, dark) = ([150, 75, 30], [60, 30, 12]);
        let whole = area(-100.0, -100.0, 100.0, 100.0);
        assert_eq!(whole.colors, [dark, dark, lit, lit]);
        assert_eq!(whole.frame.size, Vec2::splat(20.0));
        // Over the lit west cell alone, its color; over none of the ground, all of it.
        let west = area(0.0, 10.0, 10.0, 30.0);
        assert_eq!(west.colors, [[200, 100, 50]; 4]);
        assert_eq!(west.frame.corner, Vec2::new(0.0, 10.0));
        assert_eq!(west.frame.size, Vec2::splat(10.0));
        assert_eq!(area(50.0, 50.0, 60.0, 60.0), whole);
    }
}
