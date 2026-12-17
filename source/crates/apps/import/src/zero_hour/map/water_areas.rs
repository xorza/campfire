use crate::zero_hour::format::map::PATHFIND_CELL;
use crate::zero_hour::format::map::map_file::MapHeights;
use crate::zero_hour::format::map::water_area::WaterArea;

/// A map's water areas, as the game finds the water at a point and the pathfinder its water
/// cells (09-zero-hour.md, Water walls the ground layer).
#[derive(Debug, Clone, Copy)]
pub(crate) struct WaterAreas<'a> {
    areas: &'a [WaterArea],
}

impl<'a> WaterAreas<'a> {
    pub(crate) const fn new(areas: &'a [WaterArea]) -> Self {
        Self { areas }
    }

    /// The water's height at `point`, in whole units: the highest of the areas that hold it, of
    /// those from 0 high, as `TerrainLogic::getWaterHandle` takes them from a height of 0; none
    /// where no area holds it.
    pub(crate) fn height_at(&self, point: [i32; 2]) -> Option<i32> {
        let mut found = None;
        for area in self.areas {
            if area.height() >= found.unwrap_or(0) && area.holds(point) {
                found = Some(area.height());
            }
        }
        found
    }

    /// Each cell of `heights`, row after row in the file's order, whether the pathfinder makes it
    /// water, as `Pathfinder::classifyMapCell` does when a corner of it lies under the water
    /// there: the corner's ground, its sample's, the nearest sample's past the heights as the
    /// ground's height clamps, below the water's height at the corner.
    pub(crate) fn cells(&self, heights: &MapHeights) -> Vec<bool> {
        let MapHeights {
            width,
            depth,
            border,
            samples,
            ..
        } = heights;
        let (width, depth) = (*width, *depth);
        let place = |at: usize| {
            let at = i64::try_from(at).expect("a map's sample fits i64");
            let border = i64::try_from(*border).expect("a map's border fits i64");
            i32::try_from((at - border) * PATHFIND_CELL).expect("a map's corner fits i32")
        };
        // A corner each, `width + 1` a row, as the last cells' far corners lie past the samples.
        let corners = width + 1;
        let mut under = Vec::with_capacity(corners * (depth + 1));
        for row in 0..=depth {
            for column in 0..=width {
                let sample = samples[row.min(depth - 1) * width + column.min(width - 1)];
                let water = self.height_at([place(column), place(row)]);
                // A sample is 0.625 high a step: `5 · sample / 8 < height`, exactly.
                under.push(
                    water.is_some_and(|height| i64::from(sample) * 5 < i64::from(height) * 8),
                );
            }
        }
        (0..depth)
            .flat_map(|row| (0..width).map(move |column| (row, column)))
            .map(|(row, column)| {
                let at = row * corners + column;
                under[at] || under[at + 1] || under[at + corners] || under[at + corners + 1]
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zero_hour::format::map::water_area::WaterKind;

    #[test]
    fn a_cell_is_water_where_a_corner_lies_below_the_highest_area_over_it() {
        let square = |height: i32, [x0, y0, x1, y1]: [i32; 4]| {
            let points = vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
            WaterArea::new(height, points, WaterKind::Standing)
        };
        // A pond 2 high over the map's corner, a pond 9 high within it over its middle, and a
        // pond below 0, which no point takes.
        let areas = [
            square(2, [-5, -5, 25, 25]),
            square(9, [5, 5, 15, 15]),
            square(-1, [-50, -50, 50, 50]),
        ];
        let water = WaterAreas::new(&areas);
        assert_eq!(water.height_at([0, 0]), Some(2));
        assert_eq!(water.height_at([10, 10]), Some(9));
        assert_eq!(water.height_at([40, 40]), None);
        // 3 × 3 samples, a border of 0, 10 apart, each 3 steps high, 1.875, but the middle, 15
        // steps, 9.375: below 2 every corner but the middle, which lies in the pond 9 high and
        // above it; so each of the four cells has a corner under water. With the ponds 1 high,
        // over no corner's ground, none.
        let heights = MapHeights {
            width: 3,
            depth: 3,
            border: 0,
            boundary: None,
            samples: vec![3, 3, 3, 3, 15, 3, 3, 3, 3],
        };
        assert_eq!(water.cells(&heights), [true; 9]);
        let low = [square(1, [-5, -5, 25, 25])];
        assert_eq!(WaterAreas::new(&low).cells(&heights), [false; 9]);
        // A pond over the corner (0, 0) alone makes the one cell of that corner water.
        let corner = [square(2, [-5, -5, 5, 5])];
        let mut first = [false; 9];
        first[0] = true;
        assert_eq!(WaterAreas::new(&corner).cells(&heights), first);
    }
}
