use gltf_json::material::{PbrMetallicRoughness, StrengthFactor};
use gltf_json::scene::UnitQuaternion;

use super::*;

#[test]
fn a_glb_holds_its_json_and_its_buffer_each_padded_to_4_bytes() {
    let mut glb = GlbBuilder::new();
    let position = glb.positions(&[[1.0, 2.0, 3.0], [4.0, -5.0, 0.1]]);
    let color = glb.colors(&[[1, 2, 3, 4]]);
    let texture = glb.texture(
        "../a.ktx2".to_owned(),
        WrappingMode::ClampToEdge,
        WrappingMode::Repeat,
    );
    assert_eq!(
        [position.value(), color.value(), texture.value()],
        [0, 1, 0]
    );
    assert_eq!(glb.floats_of(position), [1.0, 2.0, 3.0, 4.0, -5.0, 0.1]);
    assert_eq!(glb.colors_of(color), [1, 2, 3, 4]);
    // Each kind's view, in the order it first came: attributes of 12 bytes, then of 4. A bound
    // is its `f32`'s shortest text, `0.1`, not its `f64`'s, the sampler's `wrapT` of `REPEAT`,
    // glTF's default, goes, and each object's members stand in the order of their names.
    let json = concat!(
        r#"{"accessors":[{"bufferView":0,"componentType":5126,"count":2,"max":[4.0,2.0,3.0],"min":[1.0,-5.0,0.1],"type":"VEC3"},"#,
        r#"{"bufferView":1,"componentType":5121,"count":1,"normalized":true,"type":"VEC4"}],"#,
        r#""asset":{"generator":"campfire-import","version":"2.0"},"#,
        r#""bufferViews":[{"buffer":0,"byteLength":24,"byteOffset":0,"byteStride":12,"target":34962},"#,
        r#"{"buffer":0,"byteLength":4,"byteOffset":24,"byteStride":4,"target":34962}],"buffers":[{"byteLength":28}],"#,
        r#""images":[{"uri":"../a.ktx2"}],"samplers":[{"wrapS":33071}],"scene":0,"scenes":[{}],"#,
        r#""textures":[{"sampler":0,"source":0}]}"#,
    );
    // The JSON padded with spaces to 4 bytes; the buffer, 28 bytes, needs none.
    let padded = json.len().next_multiple_of(4);
    let word = |value: usize| u32::try_from(value).unwrap().to_le_bytes();
    let bytes = glb.encode();
    assert_eq!(bytes[..4], *b"glTF");
    assert_eq!(bytes[4..8], word(2));
    assert_eq!(bytes[8..12], word(bytes.len()));
    assert_eq!(bytes[12..16], word(padded));
    assert_eq!(bytes[16..20], *b"JSON");
    let text = &bytes[20..20 + padded];
    assert_eq!(str::from_utf8(&text[..json.len()]).unwrap(), json);
    assert!(text[json.len()..].iter().all(|&byte| byte == b' '));
    assert_eq!(bytes.len(), 12 + 8 + padded + 8 + 28);
    let bin = &bytes[20 + padded..];
    assert_eq!(bin[..4], word(28));
    assert_eq!(bin[4..8], *b"BIN\0");
    assert_eq!(bin[8..12], 1.0_f32.to_le_bytes());
    assert_eq!(bin[32..], [1, 2, 3, 4]);
    // A model of no buffer, as one of boxes alone, holds no buffer and no BIN chunk.
    let empty = GlbBuilder::new().encode();
    let json =
        r#"{"asset":{"generator":"campfire-import","version":"2.0"},"scene":0,"scenes":[{}]}"#;
    assert_eq!(empty.len(), 12 + 8 + json.len().next_multiple_of(4));
    assert_eq!(str::from_utf8(&empty[20..20 + json.len()]).unwrap(), json);
}

/// Each field of an accessor and of a view that says where its bytes are.
type Place = (usize, Option<u64>, u64);

#[test]
fn accessors_of_one_kind_share_a_view_at_their_offsets() {
    // Positions, 24 bytes; coordinates, 16; positions again, 12, at 24 of their view;
    // indices of 16 bits, 6 bytes, then of 32, from the next multiple of 4, 8, to 20, then
    // of 16 again, to 26; weights, of 16 bytes an element; joints, 8 bytes an element as
    // coordinates are, at 16 of their view; times, data of no target.
    let mut glb = GlbBuilder::new();
    let first = glb.positions(&[[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]]);
    let coordinates = glb.coordinates(&[[0.0, 1.0], [1.0, 0.0]]);
    let second = glb.vectors(&[[7.0, 8.0, 9.0]]);
    let narrow = glb.indices(&[0, 1, 65_534]);
    let wide = glb.indices(&[0, 1, 65_535]);
    let last = glb.indices(&[2, 1, 0]);
    let weights = glb.weights(&[[1.0, 0.0, 0.0, 0.0]]);
    let joints = glb.joints(&[[1, 2, 3, 4]]);
    let times = glb.times(&[0.0, 0.5]);
    let place = |glb: &GlbBuilder, accessor: Index<Accessor>| -> Place {
        let accessor = &glb.document.accessors[accessor.value()];
        (
            accessor.buffer_view.unwrap().value(),
            accessor.byte_offset.map(|offset| offset.0),
            accessor.count.0,
        )
    };
    let accessors = [
        first,
        coordinates,
        second,
        narrow,
        wide,
        last,
        weights,
        joints,
        times,
    ];
    assert_eq!(
        accessors.map(|accessor| place(&glb, accessor)),
        [
            (0, None, 2),
            (1, None, 2),
            (0, Some(24), 1),
            (2, None, 3),
            (2, Some(8), 3),
            (2, Some(20), 3),
            (3, None, 1),
            (1, Some(16), 1),
            (4, None, 2),
        ]
    );
    assert_eq!(glb.floats_of(second), [7.0, 8.0, 9.0]);
    assert_eq!(glb.indices_of(narrow), [0, 1, 65_534]);
    assert_eq!(glb.indices_of(wide), [0, 1, 65_535]);
    assert_eq!(glb.indices_of(last), [2, 1, 0]);
    assert_eq!(glb.joints_of(joints), [1, 2, 3, 4]);
    let component = |accessor: Index<Accessor>| {
        glb.document.accessors[accessor.value()]
            .component_type
            .unwrap()
            .0
    };
    assert_eq!(
        [component(narrow), component(wide)],
        [ComponentType::U16, ComponentType::U32]
    );

    // The views, each from a multiple of 4: 36 bytes of positions; 24 of coordinates and
    // joints, from 36; 26 of indices, from 60; 16 of weights, from 88, past 2 bytes of padding;
    // 8 of times, from 104.
    let bytes = glb.encode();
    let length = usize::try_from(u32::from_le_bytes(bytes[12..16].try_into().unwrap())).unwrap();
    let json = str::from_utf8(&bytes[20..20 + length]).unwrap();
    let views = concat!(
        r#""bufferViews":["#,
        r#"{"buffer":0,"byteLength":36,"byteOffset":0,"byteStride":12,"target":34962},"#,
        r#"{"buffer":0,"byteLength":24,"byteOffset":36,"byteStride":8,"target":34962},"#,
        r#"{"buffer":0,"byteLength":26,"byteOffset":60,"target":34963},"#,
        r#"{"buffer":0,"byteLength":16,"byteOffset":88,"byteStride":16,"target":34962},"#,
        r#"{"buffer":0,"byteLength":8,"byteOffset":104}],"buffers":[{"byteLength":112}]"#,
    );
    assert!(json.contains(views), "{json}");
    // The wide indices' third, 65,535 in 32 bits, at 8 of the indices' view.
    let buffer = &bytes[20 + length + 8..];
    assert_eq!(buffer[60 + 8 + 8..60 + 8 + 12], 65_535_u32.to_le_bytes());
    assert_eq!(buffer[60 + 4..60 + 6], 65_534_u16.to_le_bytes());
}

/// Materials of one texture share it: one of the same image and wrap is the same texture; one
/// of another wrap is a texture of the same image with a sampler of its own; one of another
/// image with that wrap shares its sampler. Three textures, two images, two samplers.
#[test]
fn each_image_sampler_and_texture_is_pushed_once() {
    use WrappingMode::{ClampToEdge, Repeat};
    let mut glb = GlbBuilder::new();
    let mut texture = |uri: &str, wrap_s, wrap_t| glb.texture(uri.to_owned(), wrap_s, wrap_t);
    let first = texture("a", Repeat, Repeat);
    let again = texture("a", Repeat, Repeat);
    let clamped = texture("a", ClampToEdge, Repeat);
    let other = texture("b", ClampToEdge, Repeat);
    assert_eq!(
        [first, again, clamped, other].map(|texture| texture.value()),
        [0, 0, 1, 2]
    );
    let document = &glb.document;
    assert_eq!(
        [
            document.images.len(),
            document.samplers.len(),
            document.textures.len()
        ],
        [2, 2, 3]
    );
    let parts = |at: usize| {
        let texture = &document.textures[at];
        [texture.source.value(), texture.sampler.unwrap().value()]
    };
    assert_eq!([parts(0), parts(1), parts(2)], [[0, 0], [0, 1], [1, 1]]);
}

/// A document that breaks glTF's schema, a primitive's accessor past the last, is found.
#[test]
fn a_document_against_gltf_s_schema_is_found() {
    let mut glb = GlbBuilder::new();
    glb.positions(&[[0.0; 3]]);
    assert!(GlbBuilder::problems(&glb.document).is_empty());
    glb.document.accessors[0].buffer_view = Some(Index::new(5));
    assert_eq!(
        GlbBuilder::problems(&glb.document),
        ["accessors[0].bufferView: Index out of bounds"]
    );
}

#[test]
fn a_pushed_node_mesh_and_skin_take_the_next_index_of_their_list() {
    let mut glb = GlbBuilder::new();
    let named = |name: &str| Node {
        name: Some(name.to_owned()),
        ..Node::default()
    };
    let nodes = [glb.node(named("hull")), glb.node(named("turret"))];
    assert_eq!(nodes.map(|node| node.value()), [0, 1]);
    let mesh = |name: &str| Mesh {
        extensions: None,
        extras: Extras::default(),
        name: Some(name.to_owned()),
        primitives: Vec::new(),
        weights: None,
    };
    let meshes = [glb.mesh(mesh("hull")), glb.mesh(mesh("turret"))];
    assert_eq!(meshes.map(|mesh| mesh.value()), [0, 1]);
    let skin = |joint| Skin {
        extensions: None,
        extras: Extras::default(),
        inverse_bind_matrices: None,
        joints: vec![joint],
        name: None,
        skeleton: None,
    };
    let skins = [glb.skin(skin(nodes[0])), glb.skin(skin(nodes[1]))];
    assert_eq!(skins.map(|skin| skin.value()), [0, 1]);
    // The document holds what was pushed, in its order.
    let document = glb.document();
    let nodes: Vec<_> = (document.nodes.iter())
        .map(|node| node.name.as_deref())
        .collect();
    assert_eq!(nodes, [Some("hull"), Some("turret")]);
    let meshes: Vec<_> = (document.meshes.iter())
        .map(|mesh| mesh.name.as_deref())
        .collect();
    assert_eq!(meshes, [Some("hull"), Some("turret")]);
    let joints = document.skins.iter().map(|skin| skin.joints[0].value());
    assert_eq!(joints.collect::<Vec<_>>(), [0, 1]);
}

#[test]
fn a_move_moves_each_root_of_the_scene_and_no_child() {
    // A root at rest gains the move as its translation, a root already moved adds it, a root of
    // a matrix adds it to the matrix's translation, and a child keeps its own.
    let mut glb = GlbBuilder::new();
    let rest = glb.node(Node::default());
    let moved = glb.node(Node {
        translation: Some([1.0, 2.0, 3.0]),
        ..Node::default()
    });
    let mut identity = [0.0; 16];
    for diagonal in [0, 5, 10, 15] {
        identity[diagonal] = 1.0;
    }
    identity[12] = 4.0;
    let matrix = glb.node(Node {
        matrix: Some(identity),
        ..Node::default()
    });
    let child = glb.node(Node {
        translation: Some([0.5, 0.0, 0.0]),
        ..Node::default()
    });
    glb.child(moved, child);
    glb.scene().nodes = vec![rest, moved, matrix];
    glb.moved([-2.5, 0.0, 1.0]);
    let document = glb.document();
    let node = |index: Index<Node>| &document.nodes[index.value()];
    assert_eq!(node(rest).translation, Some([-2.5, 0.0, 1.0]));
    assert_eq!(node(moved).translation, Some([-1.5, 2.0, 4.0]));
    assert_eq!(node(matrix).translation, None);
    assert_eq!(node(matrix).matrix.unwrap()[12..15], [1.5, 0.0, 1.0]);
    assert_eq!(node(child).translation, Some([0.5, 0.0, 0.0]));
}

/// A node and a material write no value glTF gives them when absent: a node at rest, its
/// rotation of identity with negative zeros and its translation of zero, writes its name alone,
/// and a default material nothing but its name, where a turned node and a material of no metal
/// keep what differs (09-zero-hour.md, A model file writes no default and no long float).
#[test]
fn a_document_writes_no_value_gltf_gives_when_absent() {
    let mut glb = GlbBuilder::new();
    for (name, rotation, translation) in [
        ("rest", [-0.0, -0.0, 0.0, 1.0], [0.0, -0.0, 0.0]),
        ("turned", [0.0, 0.0, 1.0, 0.0], [0.0, 2.0, 0.0]),
    ] {
        glb.node(Node {
            name: Some(name.to_owned()),
            rotation: Some(UnitQuaternion(rotation)),
            translation: Some(translation),
            scale: Some([1.0, 1.0, 1.0]),
            ..Node::default()
        });
    }
    glb.material(Material {
        name: Some("plain".to_owned()),
        ..Material::default()
    });
    glb.material(Material {
        name: Some("dull".to_owned()),
        pbr_metallic_roughness: PbrMetallicRoughness {
            metallic_factor: StrengthFactor(0.0),
            ..PbrMetallicRoughness::default()
        },
        ..Material::default()
    });
    let bytes = glb.encode();
    let length = usize::try_from(u32::from_le_bytes(bytes[12..16].try_into().unwrap())).unwrap();
    let json = str::from_utf8(&bytes[20..20 + length]).unwrap().trim_end();
    assert_eq!(
        json,
        concat!(
            r#"{"asset":{"generator":"campfire-import","version":"2.0"},"#,
            r#""materials":[{"name":"plain"},{"name":"dull","pbrMetallicRoughness":{"metallicFactor":0.0}}],"#,
            r#""nodes":[{"name":"rest"},{"name":"turned","rotation":[0.0,0.0,1.0,0.0],"translation":[0.0,2.0,0.0]}],"#,
            r#""scene":0,"scenes":[{}]}"#,
        )
    );
}
