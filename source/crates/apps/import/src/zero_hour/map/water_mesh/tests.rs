use super::*;

/// Heights of `width` columns of `samples`, a border of 0, so sample `x`, `y` lies at `10 x`,
/// `10 y`; and a ground quad for each cell, each of the diagonal `flip` gives.
fn ground(width: usize, samples: Vec<u8>, flip: bool) -> (MapHeights, Vec<GroundQuad>) {
    let depth = samples.len() / width;
    let heights = MapHeights {
        width,
        depth,
        border: 0,
        boundaries: Vec::new(),
        samples,
    };
    let quad = GroundQuad {
        uv: [Vec2::ZERO; 4],
        flip,
    };
    (heights, vec![quad; (width - 1) * (depth - 1)])
}

/// A look of no texture, white, of `fade`.
fn look(depth: f32, min_opacity: f32) -> WaterLook {
    WaterLook {
        texture: None,
        color: [1.0; 3],
        fade: WaterFade { depth, min_opacity },
    }
}

fn square(height: i32, [x0, y0, x1, y1]: [i32; 4], kind: WaterKind) -> WaterArea {
    WaterArea::new(height, vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]], kind)
}

/// The area a surface's triangles cover on the ground plane, each counter-clockwise seen from
/// above.
fn area(surface: &WaterSurface) -> f32 {
    let point = |at: u32| {
        let position = surface.vertices[at as usize].position;
        Vec2::new(position.x, -position.z)
    };
    let twice: f32 = (surface.triangles.iter())
        .map(|&[a, b, c]| {
            let twice = (point(b) - point(a)).perp_dot(point(c) - point(a));
            assert!(
                twice > 0.0,
                "a triangle is counter-clockwise seen from above"
            );
            twice
        })
        .sum();
    twice / 2.0
}

#[test]
fn standing_water_covers_the_ground_below_it_within_the_heights() {
    // Flat ground 0 high, 3 × 3 samples from 0 to 20; a pond 2 high from -5 to 25, cut to the
    // heights' 400 square units; at a fade of 4 and a least opacity of 0.5, its depth over 2,
    // so all of it shows 0.5. Its texture's coordinates are its point over 150.
    let (heights, quads) = ground(3, vec![0; 9], false);
    let ground = WaterGround {
        heights: &heights,
        quads: &quads,
    };
    let pond = [square(2, [-5, -5, 25, 25], WaterKind::Standing)];
    let surfaces = WaterMesh::draw(&pond, ground, &look(4.0, 0.5));
    let [surface] = &*surfaces else {
        panic!("one surface, of standing water");
    };
    assert_eq!(surface.flow, Vec2::ZERO);
    // A cut at a cell's side rounds its share of the pond's edge in an f32, so its point and
    // its coordinates lie within a few ulps of the side's.
    assert!((area(surface) - 400.0).abs() < 1e-3);
    for vertex in &surface.vertices {
        assert_eq!(vertex.position.y, 2.0);
        assert_eq!(vertex.opacity, 0.5);
        let point = Vec2::new(vertex.position.x, -vertex.position.z);
        assert!((vertex.uv - point / 150.0).abs().max_element() < 1e-6);
    }
    // At no opacity, or a pond below the ground, none; a pond of two points draws none either.
    assert!(WaterMesh::draw(&pond, ground, &look(4.0, 0.0)).is_empty());
    let low = [square(0, [-5, -5, 25, 25], WaterKind::Standing)];
    assert!(WaterMesh::draw(&low, ground, &look(4.0, 0.5)).is_empty());
    let line = [WaterArea::new(
        2,
        vec![[0, 0], [20, 20]],
        WaterKind::Standing,
    )];
    assert!(WaterMesh::draw(&line, ground, &look(4.0, 0.5)).is_empty());
}

#[test]
fn water_fades_with_its_depth_to_where_the_ground_meets_it() {
    // Ground that rises 1.25 a column of 10, 0.125 a unit, east: under water 2 high it lies
    // below the water from x 0 to 16, 16 × 20 = 320 square units. Of a fade of 2 and a least
    // opacity of 1, the opacity is the depth over 2: 1 at x 0, 0.375 at x 10, 0 at x 16.
    let (heights, quads) = ground(3, vec![0, 2, 4, 0, 2, 4, 0, 2, 4], false);
    let ground = WaterGround {
        heights: &heights,
        quads: &quads,
    };
    let pond = [square(2, [0, 0, 20, 20], WaterKind::Standing)];
    let surfaces = WaterMesh::draw(&pond, ground, &look(2.0, 1.0));
    // A crossing of the ground's line rounds its share in an f32, so its point lies within a
    // few of its ulps of 16.
    assert!((area(&surfaces[0]) - 320.0).abs() < 1e-3);
    for vertex in &surfaces[0].vertices {
        let x = vertex.position.x;
        assert!((vertex.opacity - (1.0 - x / 16.0)).abs() < 1e-5, "{x}");
        assert!(x <= 16.0 + 1e-4);
    }
    // At a least opacity of 0.5 and a fade of 4, the opacity grows by 1 over 2 deep, up to 0.5
    // at 1 deep, x 8: 0.5 from x 0 to 8, then down to 0 at x 16; at a fade of 0, 0.5 throughout.
    let surfaces = WaterMesh::draw(&pond, ground, &look(4.0, 0.5));
    for vertex in &surfaces[0].vertices {
        let x = vertex.position.x;
        let expected = ((2.0 - x / 8.0) / 2.0).min(0.5);
        assert!((vertex.opacity - expected).abs() < 1e-5, "{x}");
    }
    let crossed =
        (surfaces[0].vertices.iter()).any(|vertex| (vertex.position.x - 8.0).abs() < 1e-4);
    assert!(crossed, "the fade's most splits the water at x 8");
    let uniform = WaterMesh::draw(&pond, ground, &look(0.0, 0.5));
    assert!(
        uniform[0]
            .vertices
            .iter()
            .all(|vertex| vertex.opacity == 0.5)
    );
}

#[test]
fn a_cell_s_diagonal_shapes_the_water_over_it() {
    // One cell whose corner (10, 10) stands 8 steps, 5, high, under water 2 high. Split from
    // (0, 0) to (10, 10), each half rises to it along one axis, 0.5 a unit, and lies below the
    // water 4 units in: 2 × (50 − 18) = 64 square units. Split from (0, 10) to (10, 0), one half
    // lies flat, 50, and the other rises 0.5 a unit from its diagonal, below the water within 4
    // of it, 50 − 18 = 32: 82.
    for (flip, covered) in [(true, 64.0), (false, 82.0)] {
        let (heights, quads) = ground(2, vec![0, 0, 0, 8], flip);
        let ground = WaterGround {
            heights: &heights,
            quads: &quads,
        };
        let pond = [square(2, [0, 0, 10, 10], WaterKind::Standing)];
        let surfaces = WaterMesh::draw(&pond, ground, &look(0.0, 1.0));
        assert!((area(&surfaces[0]) - covered).abs() < 1e-3, "{flip}");
    }
}

#[test]
fn a_river_is_a_strip_of_its_rows_that_flows() {
    // A river of four points from point 0: its rows (1, 0) and (2, 3), one rectangle; its first
    // row 20 wide and its length half its three sides', 30, less that row, 10, half a repeat.
    // Each row's point after the start's side is 0.5 across the texture, the other 0.
    let (heights, quads) = ground(3, vec![0; 9], false);
    let ground = WaterGround {
        heights: &heights,
        quads: &quads,
    };
    let points = vec![[0, 0], [0, 20], [20, 20], [20, 0]];
    let river = [WaterArea::new(
        3,
        points.clone(),
        WaterKind::River { start: 0 },
    )];
    let surfaces = WaterMesh::draw(&river, ground, &look(0.0, 1.0));
    let [surface] = &*surfaces else {
        panic!("one surface, of rivers");
    };
    assert_eq!(surface.flow, Vec2::new(0.0, -0.06));
    assert_eq!(area(surface), 400.0);
    let uv_at = |x: f32, y: f32| {
        let vertex = (surface.vertices.iter())
            .find(|vertex| vertex.position.x == x && vertex.position.z == -y)
            .unwrap();
        vertex.uv
    };
    assert_eq!(uv_at(0.0, 20.0), Vec2::new(0.5, 0.0));
    assert_eq!(uv_at(0.0, 0.0), Vec2::new(0.0, 0.0));
    assert_eq!(uv_at(20.0, 0.0), Vec2::new(0.0, 0.5));
    assert_eq!(uv_at(10.0, 0.0), Vec2::new(0.0, 0.25));
    // A start at its last point, or a river of three points, draws none.
    for (points, start) in [(points, 3), (vec![[0, 0], [0, 20], [20, 20]], 0)] {
        let short = [WaterArea::new(3, points, WaterKind::River { start })];
        assert!(WaterMesh::draw(&short, ground, &look(0.0, 1.0)).is_empty());
    }
}

#[test]
fn the_water_s_color_is_the_terrain_s_light_by_the_time_s_or_its_own() {
    let mut transparency = WaterTransparency::default();
    let lights = [
        GameLight {
            ambient: [0.25, 0.5, 0.125],
            diffuse: [0.5, 0.5, 0.5],
            position: [0.0, 0.6, -0.5],
        },
        GameLight {
            ambient: [1.0; 3],
            diffuse: [1.0; 3],
            position: [0.0, 0.0, 1.0],
        },
    ];
    // White: the first light's ambient, plus the first's diffuse by its 0.5 downward, the second
    // shining up and adding none: 0.5, 0.75, 0.375; times the time's red 1, green 0, blue 1.
    let look = WaterLook::new(&transparency, [255, 0, 255, 255], &lights, None);
    assert_eq!(look.color, [0.5, 0.0, 0.375]);
    assert_eq!(
        look.fade,
        WaterFade {
            depth: 3.0,
            min_opacity: 1.0
        }
    );
    // A light past 1 is held to it.
    let bright = [GameLight {
        ambient: [2.0, 0.0, 0.0],
        ..lights[0]
    }];
    let look = WaterLook::new(&transparency, [255; 4], &bright, None);
    assert_eq!(look.color, [1.0, 0.25, 0.25]);
    // Its own color, by 255; black, white.
    transparency.color = [51, 0, 255];
    let look = WaterLook::new(&transparency, [0; 4], &lights, None);
    assert_eq!(look.color, [0.2, 0.0, 1.0]);
    transparency.color = [0; 3];
    let look = WaterLook::new(&transparency, [0; 4], &lights, None);
    assert_eq!(look.color, [1.0; 3]);
}
