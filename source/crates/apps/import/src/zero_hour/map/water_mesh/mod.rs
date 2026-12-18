use std::array;

use bevy_math::{Vec2, Vec3};
use campfire_client_files::{GroundQuad, WaterSurface, WaterVertex};
use campfire_values::PackagePath;

use crate::zero_hour::format::ini::water_ini::WaterTransparency;
use crate::zero_hour::format::map::PATHFIND_CELL;
use crate::zero_hour::format::map::map_file::{GameLight, MapHeights};
use crate::zero_hour::format::map::water_area::{WaterArea, WaterKind};
use crate::zero_hour::map::convex_clip::ConvexClip;
use crate::zero_hour::map::ears;

/// A map's water as the terrain file's surfaces (02-engine-core.md, Water is a surface of the
/// terrain file): each area's triangles cut by the ground's, kept where the ground lies below the
/// water, each vertex of the opacity of its depth; its standing water one surface, its rivers
/// another, which flows.
#[derive(Debug)]
pub(crate) struct WaterMesh<'a> {
    ground: WaterGround<'a>,
    fade: WaterFade,
    /// A water triangle cut to a ground triangle in turn, and a part of it cut by its depth.
    clip: ConvexClip<Corner>,
    part: ConvexClip<Corner>,
    piece: Vec<Corner>,
}

/// The ground water is drawn over: the map's heights, and its ground quads, as the terrain file
/// holds them, of each cell's diagonal.
#[derive(Debug, Clone, Copy)]
pub(crate) struct WaterGround<'a> {
    pub(crate) heights: &'a MapHeights,
    pub(crate) quads: &'a [GroundQuad],
}

/// How a map's water is drawn: its texture, none of one no archive holds; its color, red, green
/// and blue from 0 to 1, unlit; and how its opacity fades with its depth.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct WaterLook {
    pub(crate) texture: Option<PackagePath>,
    pub(crate) color: [f32; 3],
    pub(crate) fade: WaterFade,
}

/// How water's opacity grows with its depth over the ground, as the game's shore blends it
/// (`BaseHeightMapRenderObjClass::updateShorelineTile`): its depth over `depth · min_opacity`,
/// up to `min_opacity` held to 1, which deeper water keeps, as the frame is cleared to it; the
/// same throughout, of a depth of 0 or less, which blends no shore.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct WaterFade {
    pub(crate) depth: f32,
    pub(crate) min_opacity: f32,
}

/// A corner of a water polygon being cut: its point on the game's ground plane, and its texture's
/// coordinates there.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Corner {
    point: Vec2,
    uv: Vec2,
}

/// The ground's plane over one of its triangles, whose height at a point of the triangle is the
/// drawn ground's there.
#[derive(Debug, Clone, Copy)]
struct GroundPlane {
    origin: Vec3,
    /// The height's change a unit along `x` and along `y`.
    slope: Vec2,
}

/// The repeats of its texture a water area takes a unit of the world, on each axis, as
/// `drawTrapezoidWater` divides a point by its `waterFactor`, 150.
const UNITS_A_REPEAT: f32 = 150.0;

/// A river's texture's coordinate across its strip at its first point's side and at its other
/// side, as `drawRiverWater` draws the first up to `HEIGHT_TO_USE`.
const RIVER_ACROSS: [f32; 2] = [0.5, 0.0];

/// How far a river's texture flows each second along it, in repeats: `drawRiverWater`'s `v` runs
/// back by 0.002 a frame (`WaterRenderObjClass::update`), at 30 frames a second.
const RIVER_FLOW: f32 = 0.06;

impl WaterMesh<'_> {
    /// The surfaces of `areas` over `ground`, as `look` draws them: one of standing water, an
    /// area of more than two points, as the game draws no other, cut into its ears, or, of a
    /// polygon that crosses itself, a fan from its first point, as the game draws every area; and
    /// one of rivers, each a strip from its start (`drawRiverWater`); a surface of no triangle,
    /// and every surface of water no opacity shows, none.
    pub(crate) fn draw(
        areas: &[WaterArea],
        ground: WaterGround<'_>,
        look: &WaterLook,
    ) -> Vec<WaterSurface> {
        let surface = |flow: Vec2| WaterSurface {
            texture: look.texture.clone(),
            color: look.color,
            flow,
            vertices: Vec::new(),
            triangles: Vec::new(),
        };
        let MapHeights { width, depth, .. } = *ground.heights;
        debug_assert_eq!(
            ground.quads.len(),
            width.saturating_sub(1) * depth.saturating_sub(1),
            "a quad for each cell"
        );
        let mut standing = surface(Vec2::ZERO);
        let mut rivers = surface(Vec2::new(0.0, -RIVER_FLOW));
        if look.fade.most() > 0.0 {
            let mut mesh = WaterMesh {
                ground,
                fade: look.fade,
                clip: ConvexClip::default(),
                part: ConvexClip::default(),
                piece: Vec::new(),
            };
            for area in areas {
                // A water area's height is a map's, a few hundred units at most, exact in an f32.
                let height = area.height() as f32;
                let (triangles, surface) = match area.kind() {
                    WaterKind::Standing => (Self::standing(area.points()), &mut standing),
                    WaterKind::River { start } => (Self::river(area.points(), start), &mut rivers),
                };
                for triangle in triangles {
                    mesh.lay(triangle, height, surface);
                }
            }
        }
        [standing, rivers]
            .into_iter()
            .filter(|surface| !surface.triangles.is_empty())
            .collect()
    }

    /// The triangles of a standing area of `points`, each corner's texture coordinates its point
    /// over `UNITS_A_REPEAT`; none of two points or fewer.
    fn standing(points: &[[i32; 2]]) -> Vec<[Corner; 3]> {
        if points.len() <= 2 {
            return Vec::new();
        }
        let triangles = ears::cut(points)
            .unwrap_or_else(|| (1..points.len() - 1).map(|at| [0, at, at + 1]).collect());
        let corner = |at: usize| {
            let point = Vec2::from_array(points[at].map(|value| value as f32));
            Corner {
                point,
                uv: point / UNITS_A_REPEAT,
            }
        };
        triangles
            .into_iter()
            .filter_map(|triangle| Corner::turned(triangle.map(corner)))
            .collect()
    }

    /// The triangles of a river of `points` from its point `start`: a row of the strip each pair
    /// of points outward from `start` and the one after it, half the points' count of rows, each
    /// row's texture coordinate along the river its share of the river's length in the first
    /// row's widths, the rows' rectangles cut each into two triangles; none for a start at or
    /// past its last point, as the game draws none, for fewer than two rows, or a first row of no
    /// width, which repeats its texture without end.
    fn river(points: &[[i32; 2]], start: usize) -> Vec<[Corner; 3]> {
        let count = points.len();
        let rectangles = (count / 2).saturating_sub(1);
        if start + 1 >= count || rectangles == 0 {
            return Vec::new();
        }
        let point = |at: usize| Vec2::from_array(points[at % count].map(|value| value as f32));
        let total: f32 = (0..count - 1)
            .map(|at| point(at).distance(point(at + 1)))
            .sum();
        let end = point(start).distance(point(start + 1));
        if end <= 0.0 {
            return Vec::new();
        }
        let along = (total / 2.0 - end) / end / rectangles as f32;
        // Row `at` pairs the point `at` past `start`'s next and the point `at` before `start`,
        // round the polygon.
        let row = |at: usize| {
            let v = along * at as f32;
            let [inner, outer] = [start + 1 + at, start + count * at - at].map(point);
            let [inner_u, outer_u] = RIVER_ACROSS;
            [
                Corner {
                    point: inner,
                    uv: Vec2::new(inner_u, v),
                },
                Corner {
                    point: outer,
                    uv: Vec2::new(outer_u, v),
                },
            ]
        };
        (0..rectangles)
            .flat_map(|at| {
                let ([a, b], [c, d]) = (row(at), row(at + 1));
                [[a, b, d], [a, d, c]]
            })
            .filter_map(Corner::turned)
            .collect()
    }

    /// Lays `triangle`, of water `height` high, into `surface`: cut to each ground triangle of
    /// each cell its bounds reach, kept where the ground lies below the water, each part's
    /// corners of the opacity of their depth, split where it reaches its most so each part's
    /// opacity runs linearly.
    fn lay(&mut self, triangle: [Corner; 3], height: f32, surface: &mut WaterSurface) {
        let Some(cells) = self.ground.cells(&triangle) else {
            return;
        };
        for [column, row] in cells {
            for ground in self.ground.triangles(column, row) {
                self.clip.start(&triangle);
                for side in 0..3 {
                    let [from, to] = [ground[side], ground[(side + 1) % 3]].map(Vec3::truncate);
                    self.clip.clip(
                        |corner| (to - from).perp_dot(corner.point - from),
                        Corner::lerp,
                    );
                }
                let plane = GroundPlane::of(ground);
                let depth = |corner: Corner| height - plane.at(corner.point);
                self.clip.clip(depth, Corner::lerp);
                let corners = self.clip.corners();
                let deepest = corners.iter().map(|&at| depth(at)).fold(f32::MIN, f32::max);
                // Water level with the ground lies on no ground below it, as `isUnderwater`
                // takes ground strictly below the water.
                if deepest <= 0.0 || !self.clip.has_area(|corner| corner.point) {
                    continue;
                }
                let fade = self.fade;
                let most = fade.most();
                let Some(scale) = fade.scale() else {
                    Self::fan(corners, height, |_| most, surface);
                    continue;
                };
                let full = scale * most;
                let ramp = |corner: Corner| (depth(corner) / scale).clamp(0.0, most);
                let shallowest = corners.iter().map(|&at| depth(at)).fold(f32::MAX, f32::min);
                if deepest <= full {
                    Self::fan(corners, height, ramp, surface);
                } else if shallowest >= full {
                    Self::fan(corners, height, |_| most, surface);
                } else {
                    self.piece.clear();
                    self.piece.extend_from_slice(corners);
                    self.part.start(&self.piece);
                    self.part.clip(|corner| full - depth(corner), Corner::lerp);
                    Self::fan(self.part.corners(), height, ramp, surface);
                    self.part.start(&self.piece);
                    self.part.clip(|corner| depth(corner) - full, Corner::lerp);
                    Self::fan(self.part.corners(), height, |_| most, surface);
                }
            }
        }
    }

    /// Adds the polygon of `corners`, `height` high, as a fan of triangles from its first corner,
    /// each corner of the opacity `opacity` gives it; none of no area, and of the fan's triangles
    /// none of no area, as a corner a cut keeps on its line runs straight on.
    fn fan(
        corners: &[Corner],
        height: f32,
        opacity: impl Fn(Corner) -> f32,
        surface: &mut WaterSurface,
    ) {
        let count = corners.len();
        let twice: f32 = (0..count)
            .map(|at| corners[at].point.perp_dot(corners[(at + 1) % count].point))
            .sum();
        if count < 3 || twice <= 0.0 {
            return;
        }
        let first = u32::try_from(surface.vertices.len()).expect("a map's water fits u32");
        surface
            .vertices
            .extend(corners.iter().map(|&corner| WaterVertex {
                position: Vec3::new(corner.point.x, height, -corner.point.y),
                uv: corner.uv,
                opacity: opacity(corner),
            }));
        let turns = |at: usize| {
            let [a, b, c] = [0, at, at + 1].map(|at| corners[at].point);
            (b - a).perp_dot(c - a) > 0.0
        };
        let at = |at: usize| first + u32::try_from(at).expect("a cut triangle's corners fit u32");
        surface.triangles.extend(
            (1..count - 1)
                .filter(|&corner| turns(corner))
                .map(|corner| [first, at(corner), at(corner + 1)]),
        );
    }
}

impl WaterGround<'_> {
    /// A cell's width, 10 units (`MAP_XY_FACTOR`).
    const CELL: f32 = PATHFIND_CELL as f32;

    /// A step of height, 0.625 units (`MAP_HEIGHT_SCALE`).
    const STEP: f32 = 0.625;

    /// The cells `triangle`'s bounds reach, each a column and a row in the file's order; none
    /// past the heights.
    fn cells(&self, triangle: &[Corner; 3]) -> Option<impl Iterator<Item = [usize; 2]> + use<>> {
        let MapHeights {
            width,
            depth,
            border,
            ..
        } = *self.heights;
        let low = triangle
            .iter()
            .fold(Vec2::INFINITY, |low, at| low.min(at.point));
        let high = triangle
            .iter()
            .fold(Vec2::NEG_INFINITY, |high, at| high.max(at.point));
        let border = border as f32;
        let range = |low: f32, high: f32, samples: usize| {
            let last = samples.checked_sub(2)?;
            // A cell's place, its first sample's, held to the heights' cells; an f32 past
            // `i64` saturates, as `as` casts it, and is held alike.
            let place = |at: f32| (at / Self::CELL + border).floor() as i64;
            let first = usize::try_from(place(low).max(0)).ok()?;
            let end = usize::try_from(place(high)).ok()?.min(last);
            (first <= end).then_some(first..=end)
        };
        let columns = range(low.x, high.x, width)?;
        let rows = range(low.y, high.y, depth)?;
        Some(rows.flat_map(move |row| columns.clone().map(move |column| [column, row])))
    }

    /// The two triangles of the cell at `column` and `row`, counter-clockwise, its corners on the
    /// game's axes, meeting on the diagonal its ground quad draws.
    fn triangles(&self, column: usize, row: usize) -> [[Vec3; 3]; 2] {
        let MapHeights {
            width,
            depth,
            border,
            ref samples,
            ..
        } = *self.heights;
        let corner = |column: usize, row: usize| {
            let place = |at: usize| (at as f32 - border as f32) * Self::CELL;
            let height = f32::from(samples[row * width + column]) * Self::STEP;
            Vec3::new(place(column), place(row), height)
        };
        let [p00, p10, p01, p11] = [
            corner(column, row),
            corner(column + 1, row),
            corner(column, row + 1),
            corner(column + 1, row + 1),
        ];
        // The quads run the rows from the file's last; a quad's corners 1 and 3, which a flip
        // joins, are the cell's samples of the row after and the column after, and its own.
        let quad = self.quads[(depth - 2 - row) * (width - 1) + column];
        if quad.flip {
            [[p00, p10, p11], [p00, p11, p01]]
        } else {
            [[p00, p10, p01], [p10, p11, p01]]
        }
    }
}

impl WaterLook {
    /// The look of `transparency`'s water, of the texture `texture`: its standing color, or, of
    /// white, the terrain's light on a level ground, the first light's ambient plus each of
    /// `lights`' diffuse by its share downward, times the time of day's `diffuse`, as
    /// `drawTrapezoidWater` shades it, red by red where the game crosses red and blue; each
    /// channel held to 1, past which the game's packed color overflows; and a color of black is
    /// white, as the game draws one.
    pub(crate) fn new(
        transparency: &WaterTransparency,
        diffuse: [u8; 4],
        lights: &[GameLight],
        texture: Option<PackagePath>,
    ) -> Self {
        let channel = |value: u8| f32::from(value) / 255.0;
        let color = if transparency.color == [u8::MAX; 3] {
            let mut shade = lights.first().map_or([0.0; 3], |light| light.ambient);
            for light in lights {
                let down = -light.position[2];
                if down > 0.0 {
                    for (shade, diffuse) in shade.iter_mut().zip(light.diffuse) {
                        *shade += down * diffuse;
                    }
                }
            }
            array::from_fn(|at| (shade[at] * channel(diffuse[at])).clamp(0.0, 1.0))
        } else if transparency.color == [0; 3] {
            [1.0; 3]
        } else {
            transparency.color.map(channel)
        };
        Self {
            texture,
            color,
            fade: WaterFade {
                depth: transparency.depth,
                min_opacity: transparency.min_opacity,
            },
        }
    }
}

impl WaterFade {
    /// The most opacity water shows, its least opacity held from 0 to 1.
    const fn most(self) -> f32 {
        self.min_opacity.clamp(0.0, 1.0)
    }

    /// The depth over which its opacity grows by 1, `depth · min_opacity`; none of a depth of 0 or
    /// less, which blends no shore, or of no opacity.
    fn scale(self) -> Option<f32> {
        let scale = self.depth * self.min_opacity;
        (self.depth > 0.0 && scale > 0.0).then_some(scale)
    }
}

impl Corner {
    /// The corner `share` of the way from `from` to `to`.
    fn lerp(from: Self, to: Self, share: f32) -> Self {
        Self {
            point: from.point.lerp(to.point, share),
            uv: from.uv.lerp(to.uv, share),
        }
    }

    /// `triangle` counter-clockwise, its last two corners swapped when it runs the other way;
    /// none of no area.
    fn turned(mut triangle: [Self; 3]) -> Option<[Self; 3]> {
        let [a, b, c] = triangle.map(|corner| corner.point);
        let twice = (b - a).perp_dot(c - a);
        if twice < 0.0 {
            triangle.swap(1, 2);
        }
        (twice != 0.0).then_some(triangle)
    }
}

impl GroundPlane {
    /// The plane of the triangle `corners`, of some area.
    fn of(corners: [Vec3; 3]) -> Self {
        let [a, b, c] = corners;
        let [ab, ac] = [b - a, c - a];
        let twice = ab.truncate().perp_dot(ac.truncate());
        debug_assert!(twice != 0.0, "a ground triangle has an area");
        Self {
            origin: a,
            slope: Vec2::new(ab.z * ac.y - ac.z * ab.y, ac.z * ab.x - ab.z * ac.x) / twice,
        }
    }

    /// Its height at `point`.
    fn at(self, point: Vec2) -> f32 {
        self.origin.z + self.slope.dot(point - self.origin.truncate())
    }
}

#[cfg(test)]
mod tests;
