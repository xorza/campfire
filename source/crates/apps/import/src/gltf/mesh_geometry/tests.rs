use super::*;

const UP: [f32; 3] = [0.0, 1.0, 0.0];
const EAST: [f32; 3] = [1.0, 0.0, 0.0];
const GIVEN: TriangleOrder = TriangleOrder::Given;

/// A triangle's corners, each written out as its position, its normal and its coordinates.
type Corners = Vec<([f32; 3], [f32; 3], Option<[f32; 2]>)>;

/// The corners `primitive`'s indices name, in order.
fn corners(primitive: &PrimitiveGeometry) -> Corners {
    let corner = |&index: &u32| {
        let at = usize::try_from(index).unwrap();
        let coordinates = primitive.coordinates.as_ref().map(|list| list[at]);
        (primitive.positions[at], primitive.normals[at], coordinates)
    };
    primitive.indices.iter().map(corner).collect()
}

/// Six vertices: three of a triangle; one that repeats vertex 1 in every attribute; one at its
/// position of another normal; and one no triangle draws.
fn six() -> (MeshGeometry, [[f32; 2]; 6]) {
    let corner = [1.0, 0.0, 0.0];
    let positions = vec![
        [0.0, 0.0, 0.0],
        corner,
        [0.0, 0.0, 1.0],
        corner,
        corner,
        [9.0, 9.0, 9.0],
    ];
    let normals = vec![UP, UP, UP, UP, EAST, UP];
    let coordinates = [
        [0.0, 0.0],
        [1.0, 0.0],
        [0.0, 1.0],
        [1.0, 0.0],
        [1.0, 0.0],
        [5.0, 5.0],
    ];
    let geometry = MeshGeometry::new(positions, normals, None, &[]);
    (geometry, coordinates)
}

#[test]
fn a_primitive_holds_the_vertices_its_triangles_draw_each_once_in_the_order_of_first_use() {
    let (geometry, coordinates) = six();
    let attributes = PrimitiveAttributes {
        coordinates: Some(&coordinates),
        colors: None,
    };
    // The first triangle uses vertices 2, 1 and 0, which become 0, 1 and 2. The second's vertex
    // 3 is vertex 1 in every bit, so 1 again. The third's vertex 4 differs in its normal, a
    // vertex of its own, 3. The fourth's vertices 1 and 4 stand at one position, so it draws
    // nothing and goes, as one of a repeated vertex does. Vertex 5 is drawn by none.
    let triangles = [[2, 1, 0], [0, 3, 2], [0, 4, 2], [1, 4, 2], [0, 0, 2]];
    let primitive = geometry.primitive(&triangles, attributes, GIVEN).unwrap();
    assert_eq!(
        primitive,
        PrimitiveGeometry {
            positions: vec![
                [0.0, 0.0, 1.0],
                [1.0, 0.0, 0.0],
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
            ],
            normals: vec![UP, UP, UP, EAST],
            coordinates: Some(vec![[0.0, 1.0], [1.0, 0.0], [0.0, 0.0], [1.0, 0.0]]),
            colors: None,
            skin: None,
            indices: vec![0, 1, 2, 2, 1, 0, 2, 3, 0],
        }
    );
    // Its corners, written out, are its source's first three triangles', in order.
    let origin = ([0.0; 3], UP, Some([0.0, 0.0]));
    let far = ([0.0, 0.0, 1.0], UP, Some([0.0, 1.0]));
    let corner = |normal| ([1.0, 0.0, 0.0], normal, Some([1.0, 0.0]));
    assert_eq!(
        corners(&primitive),
        [
            [far, corner(UP), origin],
            [origin, corner(UP), far],
            [origin, corner(EAST), far],
        ]
        .concat()
    );

    // With no coordinates the primitive holds none, and the same vertices.
    let bare = geometry
        .primitive(&triangles, PrimitiveAttributes::default(), GIVEN)
        .unwrap();
    assert_eq!(
        (bare.coordinates, bare.positions.len(), &bare.indices),
        (None, 4, &primitive.indices)
    );
    // A coordinate that differs parts vertex 3 from vertex 1, as a color does: five vertices,
    // the second triangle's middle corner the new one.
    let mut apart = coordinates;
    apart[3] = [1.0, 0.5];
    let apart = PrimitiveAttributes {
        coordinates: Some(&apart),
        colors: None,
    };
    let apart = geometry.primitive(&triangles, apart, GIVEN).unwrap();
    assert_eq!(apart.coordinates.unwrap()[3], [1.0, 0.5]);
    assert_eq!(apart.indices, [0, 1, 2, 2, 3, 0, 2, 4, 0]);
    let mut colors = [[1, 1, 1, 1]; 6];
    colors[3] = [2, 2, 2, 2];
    let colored = PrimitiveAttributes {
        coordinates: None,
        colors: Some(&colors),
    };
    let colored = geometry.primitive(&triangles, colored, GIVEN).unwrap();
    assert_eq!(
        colored.colors,
        Some(vec![
            [1, 1, 1, 1],
            [1, 1, 1, 1],
            [1, 1, 1, 1],
            [2, 2, 2, 2],
            [1, 1, 1, 1]
        ])
    );
    assert_eq!(colored.indices, [0, 1, 2, 2, 3, 0, 2, 4, 0]);
    // A primitive whose every triangle draws nothing is none.
    assert_eq!(
        geometry.primitive(&[[1, 3, 4], [5, 5, 5]], attributes, GIVEN),
        None
    );
}

#[test]
fn a_triangle_of_two_corners_at_one_position_stays_when_a_pose_may_part_them() {
    // Vertices 0, 1, 3 and 4 stand at one position: 1 on another joint; 3 of another normal,
    // on vertex 0's joint; 4 on vertex 0's joint at half its weight.
    let positions = vec![[0.0; 3], [0.0; 3], [1.0, 0.0, 0.0], [0.0; 3], [0.0; 3]];
    let normals = vec![UP, UP, UP, EAST, UP];
    let whole = [1.0, 0.0, 0.0, 0.0];
    let skin = VertexSkin {
        joints: vec![
            [1, 0, 0, 0],
            [2, 0, 0, 0],
            [1, 0, 0, 0],
            [1, 0, 0, 0],
            [1, 2, 0, 0],
        ],
        weights: vec![whole, whole, whole, whole, [0.5, 0.5, 0.0, 0.0]],
    };
    let geometry = MeshGeometry::new(positions, normals, Some(skin), &[]);
    let primitive =
        |triangle| geometry.primitive(&[triangle], PrimitiveAttributes::default(), GIVEN);
    // Another joint, or another weight, may part the corners; another normal does not.
    let parted = primitive([0, 1, 2]).unwrap();
    assert_eq!(parted.indices, [0, 1, 2]);
    assert_eq!(
        parted.skin,
        Some(VertexSkin {
            joints: vec![[1, 0, 0, 0], [2, 0, 0, 0], [1, 0, 0, 0]],
            weights: vec![whole; 3],
        })
    );
    assert_eq!(primitive([0, 4, 2]).unwrap().indices, [0, 1, 2]);
    assert_eq!(primitive([0, 3, 2]), None);
}

#[test]
fn a_zero_normal_takes_its_triangles_normals_by_area_or_up() {
    // Vertex 0 lies on a triangle of area 2 facing `z` and one of area 1 facing `x`, whichever
    // primitive draws each. Vertex 4 lies on a triangle of no area: up.
    let positions = vec![
        [0.0, 0.0, 0.0],
        [2.0, 0.0, 0.0],
        [0.0, 2.0, 0.0],
        [0.0, 0.0, 1.0],
        [3.0, 3.0, 3.0],
    ];
    let triangles = [[0, 1, 2], [0, 2, 3], [4, 4, 4]];
    let normals = vec![
        [0.0; 3],
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0],
        [1.0, 0.0, 0.0],
        [0.0; 3],
    ];
    let geometry = MeshGeometry::new(positions, normals, None, &triangles);
    // Each cross product is twice its triangle's area: (2, 0, 0) × (0, 2, 0) = (0, 0, 4) and
    // (0, 2, 0) × (0, 0, 1) = (2, 0, 0); their sum, (2, 0, 4), made unit by √20.
    let length = 20.0_f32.sqrt();
    assert_eq!(
        geometry.normals,
        [
            [2.0 / length, 0.0, 4.0 / length],
            [0.0, 0.0, 1.0],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 0.0],
            UP,
        ]
    );
    // A primitive of the second triangle alone holds the normal both gave.
    let primitive = geometry.primitive(&triangles[1..2], PrimitiveAttributes::default(), GIVEN);
    assert_eq!(primitive.unwrap().normals[0], geometry.normals[0]);
}

#[test]
fn a_coordinate_that_is_not_finite_is_zero() {
    let (geometry, mut coordinates) = six();
    coordinates[1] = [f32::NAN, 0.25];
    coordinates[2] = [0.5, f32::NEG_INFINITY];
    let attributes = PrimitiveAttributes {
        coordinates: Some(&coordinates),
        colors: None,
    };
    let primitive = geometry.primitive(&[[0, 1, 2]], attributes, GIVEN).unwrap();
    assert_eq!(
        primitive.coordinates,
        Some(vec![[0.0, 0.0], [0.0, 0.25], [0.5, 0.0]])
    );
}

#[test]
fn a_primitive_writes_an_accessor_for_each_attribute_it_holds() {
    // A skin's triangle with coordinates and colors: six attributes of three vertices, and its
    // indices, in 16 bits.
    let positions = vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
    let whole = [1.0, 0.0, 0.0, 0.0];
    let skin = VertexSkin {
        joints: vec![[1, 0, 0, 0], [2, 0, 0, 0], [1, 0, 0, 0]],
        weights: vec![whole; 3],
    };
    let geometry = MeshGeometry::new(positions, vec![UP; 3], Some(skin), &[]);
    let coordinates = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]];
    let colors = [[1, 2, 3, 4], [5, 6, 7, 8], [9, 10, 11, 12]];
    let attributes = PrimitiveAttributes {
        coordinates: Some(&coordinates),
        colors: Some(&colors),
    };
    let primitive = geometry.primitive(&[[2, 0, 1]], attributes, GIVEN).unwrap();
    let mut glb = GlbBuilder::new();
    let accessors = primitive.write(&mut glb);
    let of = |semantic| accessors.attributes[&Checked::Valid(semantic)];
    assert_eq!(accessors.attributes.len(), 6);
    assert_eq!(
        glb.floats_of(of(Semantic::Positions)),
        [0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0]
    );
    assert_eq!(glb.floats_of(of(Semantic::Normals)), UP.repeat(3));
    assert_eq!(
        glb.floats_of(of(Semantic::TexCoords(0))),
        [0.0, 1.0, 0.0, 0.0, 1.0, 0.0]
    );
    assert_eq!(
        glb.colors_of(of(Semantic::Colors(0))),
        [9, 10, 11, 12, 1, 2, 3, 4, 5, 6, 7, 8]
    );
    assert_eq!(
        glb.joints_of(of(Semantic::Joints(0))),
        [1, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0]
    );
    assert_eq!(glb.floats_of(of(Semantic::Weights(0))), whole.repeat(3));
    assert_eq!(glb.indices_of(accessors.indices), [0, 1, 2]);
    // One of positions and normals alone writes those two.
    let bare = geometry
        .primitive(&[[2, 0, 1]], PrimitiveAttributes::default(), GIVEN)
        .unwrap();
    let geometry = MeshGeometry::new(bare.positions, bare.normals, None, &[]);
    let bare = geometry
        .primitive(&[[0, 1, 2]], PrimitiveAttributes::default(), GIVEN)
        .unwrap();
    let written = bare.write(&mut glb).attributes;
    let semantics: Vec<_> = written.keys().cloned().collect();
    assert_eq!(
        semantics,
        [Semantic::Positions, Semantic::Normals].map(Checked::Valid)
    );
}

/// A zigzag strip of `vertices` vertices, triangle `i` of vertices `i`, `i + 1` and `i + 2`, its
/// last triangle moved to second place.
fn strip(vertices: u8) -> (MeshGeometry, Vec<[u32; 3]>) {
    let positions = (0..vertices).map(|at| [f32::from(at), f32::from(at % 2), 0.0]);
    let mut triangles: Vec<[u32; 3]> = (0..u32::from(vertices) - 2)
        .map(|at| [at, at + 1, at + 2])
        .collect();
    let last = triangles.pop().unwrap();
    triangles.insert(1, last);
    let normals = vec![UP; usize::from(vertices)];
    (
        MeshGeometry::new(positions.collect(), normals, None, &[]),
        triangles,
    )
}

#[test]
fn a_primitive_whose_order_is_free_takes_the_vertex_cache_s_past_what_the_cache_holds() {
    let none = PrimitiveAttributes::default();
    // 17 vertices, one more than the cache holds. Given, the triangles stay: the first, the
    // last, of vertices 14 to 16, which become 3 to 5, then the second, of 1, 2 and a new one.
    let (geometry, triangles) = strip(17);
    let given = geometry.primitive(&triangles, none, GIVEN).unwrap();
    assert_eq!(given.indices[..9], [0, 1, 2, 3, 4, 5, 1, 2, 6]);
    assert_eq!(given.positions[3], [14.0, 0.0, 0.0]);
    // Free, each triangle follows the one that shares its edge, so the strip runs from its
    // first vertex to its last, the moved triangle last, and its vertices in that order.
    let free = geometry
        .primitive(&triangles, none, TriangleOrder::Free)
        .unwrap();
    let along: Vec<u32> = (0..15).flat_map(|at| [at, at + 1, at + 2]).collect();
    assert_eq!(free.indices, along);
    let positions: Vec<[f32; 3]> = (0..17_u8)
        .map(|at| [f32::from(at), f32::from(at % 2), 0.0])
        .collect();
    assert_eq!(free.positions, positions);
    // Two triangles on the same three positions, the second of another normal: the later shows
    // over the earlier, so the order stays as given.
    let stacked = |order| {
        let mut positions = free.positions.clone();
        positions.extend_from_within(..3);
        let mut normals = free.normals.clone();
        normals.extend([EAST; 3]);
        let mut triangles = triangles.clone();
        triangles.push([17, 18, 19]);
        MeshGeometry::new(positions, normals, None, &[]).primitive(&triangles, none, order)
    };
    assert_eq!(stacked(TriangleOrder::Free), stacked(GIVEN));
    assert_eq!(stacked(GIVEN).unwrap().indices[..6], given.indices[..6]);
    // 16 vertices fit the cache, which no order misses in: free or given, the same.
    let (geometry, triangles) = strip(16);
    let free = geometry.primitive(&triangles, none, TriangleOrder::Free);
    assert_eq!(free, geometry.primitive(&triangles, none, GIVEN));
    assert_eq!(free.unwrap().indices[..9], [0, 1, 2, 3, 4, 5, 1, 2, 6]);
}
