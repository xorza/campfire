use std::path::Path;

use campfire_client_files::{Blend, MaterialExtras, WearerPaint};
use campfire_codec::Json;
use campfire_store::internals::PinnedFile;

use gltf_json::material::AlphaMode;
use gltf_json::mesh::{Primitive, Semantic};
use gltf_json::texture::WrappingMode;
use gltf_json::validation::Checked;
use gltf_json::{Accessor, Index, Material, Root};

use super::*;
use crate::texture::srgb;
use crate::zero_hour::format::w3d::hierarchy::Pivot;
use crate::zero_hour::format::w3d::w3d_mesh::material_pass::{Indexing, MaterialPass, Stage};
use crate::zero_hour::format::w3d::w3d_mesh::shader::{
    DestBlend, DetailColor, PrimaryGradient, Shader, SrcBlend,
};
use crate::zero_hour::format::w3d::w3d_mesh::{Texture, VertexMaterial};
use crate::zero_hour::install::art_paths::ArtPaths;
use crate::zero_hour::install::samples::FixtureInstall;
use crate::zero_hour::looks::model_import::laid_model::{LaidMesh, LaidModel, LaidPart};
use crate::zero_hour::looks::model_nodes::LookSubObject;

fn convert(name: &str, assets: &mut ModelAssets<'_>) -> ModelImport {
    match ModelImport::convert(name, assets).unwrap() {
        Converted::Model(model) => *model,
        other => panic!("{name} converts to {other:?}"),
    }
}

/// The accessor of `semantic` that `primitive` draws with.
fn attribute(primitive: &Primitive, semantic: Semantic) -> Option<Index<Accessor>> {
    primitive.attributes.get(&Checked::Valid(semantic)).copied()
}

/// The places `indices` name.
fn places<'a, T: 'a>(indices: impl IntoIterator<Item = &'a Index<T>>) -> Vec<usize> {
    indices.into_iter().map(Index::value).collect()
}

/// `material`'s extras, which its own extension holds.
fn extras(material: &Material) -> Option<MaterialExtras> {
    let extensions = material.extensions.as_ref()?;
    let value = extensions.others.get(MaterialExtras::EXTENSION)?;
    Some(Json::convert(value).unwrap())
}

/// Whether `material` is unlit.
fn is_unlit(material: &Material) -> bool {
    let extensions = material.extensions.as_ref();
    extensions.is_some_and(|extensions| extensions.unlit.is_some())
}

/// Each material's name, base color, texture, alpha mode, two-sidedness and emissive color.
type MaterialRow<'a> = (&'a str, [f32; 4], Option<usize>, AlphaMode, bool, [f32; 3]);

/// Each node's name, children, translation, rotation and mesh.
type NodeRow<'a> = (
    &'a str,
    Vec<usize>,
    Option<[f32; 3]>,
    Option<[f32; 4]>,
    Option<usize>,
);

/// The fixture's tank, converted.
fn tank() -> ModelImport {
    let FixtureInstall {
        test_dir: _dir,
        install,
    } = FixtureInstall::new();
    let mut assets = ModelAssets::new(&install);
    convert("Tank", &mut assets)
}

#[test]
fn the_clients_fixture_is_the_model_the_import_writes() {
    // The client's test of Bevy's glTF loader reads the tank, as it depends on no import.
    // `CAMPFIRE_BLESS=1` writes it again.
    let fixture = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../client/tests/fixtures/tank.glb"
    ));
    PinnedFile::new(fixture).pin(&tank().glb.encode(), 1 << 14);
}

#[test]
fn an_hlod_becomes_nodes_on_its_pivots_with_meshes_on_glb_axes() {
    let tank = tank();
    let document = tank.glb.document();

    // The pivots, each `(x, y, z)` as `(x, z, −y)`: the turret at (1, 3, −2), its half turn
    // about W3D's `z` one about glTF's `y`; the flash bone at (0, 0, −1). Then a node for
    // each sub-object that is a mesh, on its pivot's node; the skin's at the root. The box has
    // none, and the name of no render object is dropped.
    let nodes: Vec<NodeRow<'_>> = document
        .nodes
        .iter()
        .map(|node| {
            (
                node.name.as_deref().unwrap(),
                places(node.children.iter().flatten()),
                node.translation,
                node.rotation.map(|rotation| rotation.0),
                node.mesh.map(|mesh| mesh.value()),
            )
        })
        .collect();
    let identity = Some([0.0, 0.0, 0.0, 1.0]);
    assert_eq!(
        nodes,
        [
            ("roottransform", vec![1, 3], Some([0.0; 3]), identity, None),
            (
                "turret",
                vec![2, 4],
                Some([1.0, 3.0, -2.0]),
                Some([0.0, 1.0, 0.0, 0.0]),
                None
            ),
            (
                "muzzlefx01",
                vec![5],
                Some([0.0, 0.0, -1.0]),
                identity,
                None
            ),
            ("tank.hull", vec![], None, None, Some(0)),
            ("tank.turret", vec![], None, None, Some(1)),
            ("tank.flash", vec![], None, None, Some(2)),
            ("tank.skin", vec![], None, None, Some(3)),
        ]
    );
    assert_eq!(places(&document.scenes[0].nodes), [0, 6]);
    let names: Vec<&str> = document
        .meshes
        .iter()
        .map(|mesh| mesh.name.as_deref().unwrap())
        .collect();
    assert_eq!(
        names,
        ["tank.hull", "tank.turret", "tank.flash", "tank.skin"]
    );

    // The hull: its untextured triangle first, as no texture sorts before one, then its
    // textured one, each of the three vertices it draws, in the order it draws them, on glTF's
    // axes, `V` as `1 − V`: the untextured one's vertices 2, 1 and 3, the last one's `NaN` and
    // infinite coordinates 0; the textured one's 0, 1 and 2.
    let glb = &tank.glb;
    let hull = &document.meshes[0].primitives;
    assert_eq!(hull.len(), 2);
    let hull_of = |at: usize, semantic| attribute(&hull[at], semantic).unwrap();
    assert_eq!(
        glb.floats_of(hull_of(0, Semantic::Positions)),
        [0.0, 0.0, -1.0, 1.0, 0.0, 0.0, 1.0, 0.0, -1.0]
    );
    assert_eq!(
        glb.floats_of(hull_of(0, Semantic::TexCoords(0))),
        [0.0, 0.0, 1.0, 1.0, 0.0, 0.0]
    );
    assert_eq!(
        glb.floats_of(hull_of(1, Semantic::Positions)),
        [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, -1.0]
    );
    assert_eq!(
        glb.floats_of(hull_of(1, Semantic::TexCoords(0))),
        [0.0, 1.0, 1.0, 1.0, 0.0, 0.0]
    );
    for at in [0, 1] {
        assert_eq!(
            glb.floats_of(hull_of(at, Semantic::Normals)),
            [0.0, 1.0, 0.0].repeat(3)
        );
        assert_eq!(
            glb.colors_of(hull_of(at, Semantic::Colors(0))),
            [10, 20, 30, 40].repeat(3)
        );
        assert_eq!(glb.indices_of(hull[at].indices.unwrap()), [0, 1, 2]);
    }
    assert_eq!(
        places(hull.iter().flat_map(|primitive| &primitive.material)),
        [0, 1]
    );

    // The turret's zero normal: its first vertex's from its triangle's corners (0, 0, 0),
    // (1, 0, 0) and (0, 5, 0), whose normal is (0, 0, 1). Its other normals, (0, −1, 0), are
    // (0, 0, 1) on glTF's axes. The vertex no triangle draws is not written.
    let turret = &document.meshes[1].primitives[0];
    assert_eq!(
        glb.floats_of(attribute(turret, Semantic::Normals).unwrap()),
        [0.0, 0.0, 1.0].repeat(3)
    );
    assert_eq!(attribute(turret, Semantic::TexCoords(0)), None);

    // The flash's stage of no coordinates samples D3D's (0, 0), which is glTF's, at each
    // vertex; its texture is in no archive, so its triangle is untextured.
    let flash = &document.meshes[2].primitives[0];
    let flash_coordinates = attribute(flash, Semantic::TexCoords(0)).unwrap();
    assert_eq!(glb.floats_of(flash_coordinates), [0.0; 6]);
    assert_eq!(attribute(flash, Semantic::Colors(0)), None);

    // The skin's vertices placed by their bones' poses into the model's frame: the turret's half
    // turn takes (x, y, z) to (−x, −y, z), then its move by (1, 2, 3): (1, 0, 0) to (0, 2, 3),
    // (0, 0, 1) to (1, 2, 4); the flash bone's the same turn, then its move by (0, −1, 0) +
    // (1, 2, 3) = (1, 1, 3): (0, 1, 0) to (1, 0, 3). On glTF's axes (0, 3, −2), (1, 3, 0) and
    // (1, 4, −2). Its normals turn with them, (0, 0, 1) staying up.
    let skin = &document.meshes[3].primitives[0];
    assert_eq!(
        glb.floats_of(attribute(skin, Semantic::Positions).unwrap()),
        [0.0, 3.0, -2.0, 1.0, 3.0, 0.0, 1.0, 4.0, -2.0]
    );
    assert_eq!(
        glb.floats_of(attribute(skin, Semantic::Normals).unwrap()),
        [0.0, 1.0, 0.0].repeat(3)
    );
    // Each vertex bound to its one bone, the joint of its pivot's index, at a weight of 1.
    assert_eq!(
        glb.joints_of(attribute(skin, Semantic::Joints(0)).unwrap()),
        [1, 0, 0, 0, 2, 0, 0, 0, 1, 0, 0, 0]
    );
    assert_eq!(
        glb.floats_of(attribute(skin, Semantic::Weights(0)).unwrap()),
        [1.0, 0.0, 0.0, 0.0].repeat(3)
    );
    assert_eq!(attribute(turret, Semantic::Joints(0)), None);
    // The skin's joints are the pivots' nodes, and the skin's node alone takes it. A joint's
    // inverse bind matrix undoes its pose on glTF's axes: the root's is the identity; the
    // turret's, a half turn about `y` at (1, 3, −2), is that turn, `(x, y, z)` to `(−x, y, −z)`,
    // then the move −(−1, 3, 2) = (1, −3, −2); the flash bone's, at (1, 3, −1), the turn, then
    // −(−1, 3, 1) = (1, −3, −1).
    let skins: Vec<Option<usize>> = document
        .nodes
        .iter()
        .map(|node| node.skin.map(|skin| skin.value()))
        .collect();
    assert_eq!(skins, [None, None, None, None, None, None, Some(0)]);
    assert_eq!(places(&document.skins[0].joints), [0, 1, 2]);
    let half_turn = [-1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0];
    let identity = [
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ];
    let matrices = [
        &identity[..],
        &half_turn,
        &[1.0, -3.0, -2.0, 1.0],
        &half_turn,
        &[1.0, -3.0, -1.0, 1.0],
    ];
    let inverse_bind = document.skins[0].inverse_bind_matrices.unwrap();
    assert_eq!(glb.floats_of(inverse_bind), matrices.concat());
    // The turret and the skin share one material: of no texture, under the default shader,
    // which textures.
    let materials = [turret, skin, flash].map(|primitive| primitive.material.unwrap().value());
    assert_eq!(materials, [2, 2, 3]);
}

#[test]
fn an_hlod_s_materials_are_its_shaders_and_its_parts_what_its_look_reads() {
    let tank = tank();
    let document = tank.glb.document();
    // The materials, each of the model's name and its index: the hull's diffuse (255, 128,
    // 0) as linear light; its texture `Rock.tga` is the archives' `Rock.dds`, clamped in
    // `u`; the flash adds, which glTF's material cannot say, so it has its extras, and
    // its texture `Gone.tga` is in no archive, so its white is `MissingTexture`'s
    // `0x7FFF00FF`: red and blue 1, green 0, alpha 127 / 255.
    let half = f32::from(u16::try_from(srgb::light(128)).unwrap()) / 65_536.0;
    let rows: Vec<MaterialRow<'_>> = document
        .materials
        .iter()
        .map(|material| {
            let pbr = &material.pbr_metallic_roughness;
            let texture = pbr.base_color_texture.as_ref();
            (
                material.name.as_deref().unwrap(),
                pbr.base_color_factor.0,
                texture.map(|texture| texture.index.value()),
                *material.alpha_mode.as_ref().unwrap(),
                material.double_sided,
                material.emissive_factor.0,
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("tank_0", [0.0; 4], None, AlphaMode::Opaque, false, [0.0; 3]),
            (
                "tank_1",
                [1.0, half, 0.0, 1.0],
                Some(0),
                AlphaMode::Opaque,
                false,
                [0.0; 3]
            ),
            ("tank_2", [0.0; 4], None, AlphaMode::Opaque, false, [0.0; 3]),
            (
                "tank_3",
                [1.0, 0.0, 1.0, 127.0 / 255.0],
                None,
                AlphaMode::Blend,
                true,
                [1.0, 0.0, 0.0]
            ),
        ]
    );
    // Each is rough, not metallic and of no specular, and lit, as each shader modulates; the
    // flash alone has extras, of its additive blend and no depth write, which its extension
    // names.
    for material in &document.materials {
        let pbr = &material.pbr_metallic_roughness;
        let extensions = material.extensions.as_ref().unwrap();
        assert_eq!((pbr.metallic_factor.0, pbr.roughness_factor.0), (0.0, 1.0));
        assert_eq!(extensions.specular.as_ref().unwrap().specular_factor.0, 0.0);
        assert!(!is_unlit(material));
    }
    let extras: Vec<Option<MaterialExtras>> = document.materials.iter().map(extras).collect();
    let flash = MaterialExtras {
        blend: Blend::Add,
        depth_write: false,
        depth_bias: 0,
        wearer: WearerPaint::NONE,
    };
    assert_eq!(extras, [None, None, None, Some(flash)]);
    assert_eq!(
        document.extensions_used,
        ["CAMPFIRE_material_extras", "KHR_materials_specular"]
    );
    assert_eq!(
        document.images[0].uri.as_deref(),
        Some("../textures/art/textures/rock.ktx2")
    );
    let sampler = &document.samplers[0];
    assert_eq!(
        (
            sampler.wrap_s.as_ref().unwrap(),
            sampler.wrap_t.as_ref().unwrap()
        ),
        (&WrappingMode::ClampToEdge, &WrappingMode::Repeat)
    );
    // Its aggregate, which no glTF node draws, is reported by its name.
    assert_eq!(tank.aggregates, ["tank.smoke"]);
    assert_eq!(
        tank.missing_textures,
        BTreeSet::from(["gone.tga".to_owned()])
    );

    // What the default look reads: each sub-object the HLOD keeps, the box with no node.
    let sub_object = |name: &str, pivot, drawn, hidden| LookSubObject {
        name: name.to_owned(),
        pivot,
        drawn,
        hidden,
    };
    assert_eq!(
        tank.nodes.sub_objects,
        [
            sub_object("tank.hull", 0, true, false),
            sub_object("tank.turret", 1, true, false),
            sub_object("tank.flash", 2, true, false),
            sub_object("tank.pickbox", 0, false, true),
            sub_object("tank.skin", 0, true, false),
        ]
    );
    let pivots: Vec<(&str, Option<usize>)> = tank
        .nodes
        .pivots
        .iter()
        .map(|pivot| (pivot.name.as_str(), pivot.parent))
        .collect();
    assert_eq!(
        pivots,
        [
            ("roottransform", None),
            ("turret", Some(0)),
            ("muzzlefx01", Some(1))
        ]
    );
}

#[test]
fn a_name_is_an_hlod_a_mesh_alone_or_a_render_object_that_draws_nothing() {
    let FixtureInstall {
        test_dir: _dir,
        install,
    } = FixtureInstall::new();
    let mut assets = ModelAssets::new(&install);
    // `File.Mesh` is a mesh alone, at the scene's root, and its materials are named by it.
    let hull = convert("TANK.HULL", &mut assets);
    let document = hull.glb.document();
    assert_eq!(document.nodes.len(), 1);
    assert_eq!(
        (
            document.nodes[0].name.as_deref(),
            document.nodes[0].mesh.map(|mesh| mesh.value())
        ),
        (Some("tank.hull"), Some(0))
    );
    assert_eq!(places(&document.scenes[0].nodes), [0]);
    assert_eq!(document.materials[0].name.as_deref(), Some("tank.hull_0"));
    // A mesh of an empty container is named alone; its file is the language directory's, as
    // the other `Rock01.w3d` is no W3D file.
    let rock = convert("rock01", &mut assets);
    assert_eq!(rock.glb.document().nodes[0].name.as_deref(), Some("rock01"));
    // `NULL` and a box alone draw nothing; an emitter is not converted; a name of no file
    // and a name its file lacks are missing.
    let outcome = |name: &str, assets: &mut ModelAssets<'_>| match ModelImport::convert(
        name, assets,
    )
    .unwrap()
    {
        Converted::Model(_) => "model",
        Converted::Nothing => "nothing",
        Converted::Emitter => "emitter",
        Converted::Missing => "missing",
    };
    assert_eq!(outcome("Null", &mut assets), "nothing");
    assert_eq!(outcome("prop", &mut assets), "nothing");
    assert_eq!(outcome("spray", &mut assets), "emitter");
    assert_eq!(outcome("absent", &mut assets), "missing");
    assert_eq!(outcome("tank.ghost", &mut assets), "missing");
}

#[test]
fn vertex_colors_convert_only_as_the_diffuse_color() {
    // As `MeshMatDescClass` reads them: diffuse light, with ambient or not, takes the colors;
    // with emissive light, or with none of diffuse, they go elsewhere.
    let material = |ambient, diffuse, emissive| VertexMaterial {
        ambient,
        diffuse,
        emissive,
        opacity: 1.0,
    };
    let (on, off) = ([1, 0, 0], [0; 3]);
    let one = || Some(Indexing::One(0));
    let cases = [
        (vec![material(off, on, off)], one(), true),
        (vec![material(on, on, off)], one(), true),
        (vec![material(on, off, off)], one(), false),
        (vec![material(off, on, on)], one(), false),
        (vec![material(off, off, off)], one(), false),
        // Each vertex's material counts: one emits, so the mesh's colors are not diffuse.
        (
            vec![material(off, on, off), material(off, off, on)],
            Some(Indexing::Each(vec![0, 1])),
            false,
        ),
        // A pass that names no material draws the white one, of diffuse light and none
        // emissive, whatever the mesh holds.
        (vec![material(off, off, on)], None, true),
        (Vec::new(), None, true),
    ];
    for (materials, ids, diffuse) in cases {
        let mut mesh = W3dMesh {
            positions: vec![[0.0; 3]; 2],
            materials,
            ..W3dMesh::named("mesh")
        };
        mesh.passes[0].materials = ids;
        assert_eq!(
            ModelBuilder::colors_are_diffuse(&mesh, &mesh.passes[0]),
            diffuse,
            "{:?}",
            mesh.materials
        );
    }
}

#[test]
fn a_shader_of_no_primary_gradient_draws_its_texture_alone_unlit() {
    let FixtureInstall {
        test_dir: _dir,
        install,
    } = FixtureInstall::new();
    let assets = ModelAssets::new(&install);
    // Two triangles of vertex colors, one of `Rock.tga`, which the archives hold, and one of
    // `Gone.tga`, which they do not; a diffuse of (255, 128, 0), half opaque, and `emissive`
    // light, which vertex colors allow only where no lit shader draws them.
    let mesh = |primary_gradient, emissive| W3dMesh {
        positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0; 3]],
        normals: vec![[0.0, 0.0, 1.0]; 4],
        triangles: vec![[0, 1, 2], [2, 1, 3]],
        shaders: vec![Shader {
            primary_gradient,
            ..Shader::DEFAULT
        }],
        materials: vec![VertexMaterial {
            diffuse: [255, 128, 0],
            emissive,
            opacity: 0.5,
            ..VertexMaterial::DEFAULT
        }],
        textures: ["Rock.tga", "Gone.tga"]
            .map(|name| Texture {
                name: name.to_owned(),
                flags: 0,
            })
            .into(),
        passes: vec![MaterialPass {
            materials: Some(Indexing::One(0)),
            shaders: Indexing::One(0),
            colors: Some(vec![[10, 20, 30, 40]; 4]),
            stage: Some(Stage {
                textures: Some(Indexing::Each(vec![0, 1])),
                coordinates: vec![[0.0; 2]; 4],
            }),
            detail: None,
        }],
        ..W3dMesh::named("decal")
    };
    let build = |primary_gradient, emissive| {
        let mut builder = ModelBuilder::new("decal", game_path::model("decal").unwrap());
        let mesh = mesh(primary_gradient, emissive);
        builder
            .mesh(&mesh, None, &ModelTextures::of([&mesh], &assets))
            .map(|_| builder.glb.document().clone())
    };
    // Each material's base color, whether it is textured, its emissive light and whether it
    // is unlit; whether each primitive has vertex colors.
    let rows = |document: &Root| -> Vec<([f32; 4], bool, [f32; 3], bool)> {
        document
            .materials
            .iter()
            .map(|material| {
                let pbr = &material.pbr_metallic_roughness;
                (
                    pbr.base_color_factor.0,
                    pbr.base_color_texture.is_some(),
                    material.emissive_factor.0,
                    is_unlit(material),
                )
            })
            .collect()
    };
    let colored = |document: &Root| -> Vec<bool> {
        document.meshes[0]
            .primitives
            .iter()
            .map(|primitive| attribute(primitive, Semantic::Colors(0)).is_some())
            .collect()
    };
    // Lit, the texture times the diffuse color, half opaque; the missing texture's
    // `0x7FFF00FF` times them: (1, 0.216, 0, 0.5) × (1, 0, 1, 127 / 255).
    let half = f32::from(u16::try_from(srgb::light(128)).unwrap()) / 65_536.0;
    let lit = build(PrimaryGradient::Modulate, [0; 3]).unwrap();
    assert_eq!(
        rows(&lit),
        [
            ([1.0, half, 0.0, 0.5], true, [0.0; 3], false),
            ([1.0, 0.0, 0.0, 0.5 * 127.0 / 255.0], false, [0.0; 3], false),
        ]
    );
    assert_eq!(colored(&lit), [true, true]);
    assert_eq!(
        build(PrimaryGradient::Modulate, [255, 0, 0]).unwrap_err(),
        ModelError::VertexColors
    );
    assert_eq!(lit.extensions_used, ["KHR_materials_specular"]);
    // Unlit, the texture alone: white, opaque, of no emissive light, red as it is here, or
    // vertex colors; the missing texture's color alone.
    let unlit = build(PrimaryGradient::Disable, [255, 0, 0]).unwrap();
    assert_eq!(
        rows(&unlit),
        [
            ([1.0; 4], true, [0.0; 3], true),
            ([1.0, 0.0, 1.0, 127.0 / 255.0], false, [0.0; 3], true),
        ]
    );
    assert_eq!(colored(&unlit), [false, false]);
    assert_eq!(
        unlit.extensions_used,
        ["KHR_materials_specular", "KHR_materials_unlit"]
    );
    // As glTF's JSON writes them: a specular factor of 0 beside the default color factor, and
    // the unlit extension an empty object.
    let json = Json::write(&unlit);
    assert!(
        json.contains(
            r#""KHR_materials_specular":{"specularFactor":0.0,"specularColorFactor":[1.0,1.0,1.0]}"#
        ),
        "{json}"
    );
    assert!(json.contains(r#""KHR_materials_unlit":{}"#), "{json}");
}

#[test]
fn a_triangle_of_no_texture_draws_what_its_shader_makes_of_the_null_vector() {
    let FixtureInstall {
        test_dir: _dir,
        install,
    } = FixtureInstall::new();
    let assets = ModelAssets::new(&install);
    // Seven triangles of no texture, a diffuse of (255, 128, 0) and red emissive light, each
    // under its shader: texturing off; texturing on, opaque, by an alpha test and by alpha,
    // each modulating; adding, opaque; and two whose detail stages, of no texture either,
    // scale and add.
    let shaders = [
        Shader {
            texturing: false,
            ..Shader::DEFAULT
        },
        Shader::DEFAULT,
        Shader {
            alpha_test: true,
            ..Shader::DEFAULT
        },
        Shader {
            src_blend: SrcBlend::SrcAlpha,
            dest_blend: DestBlend::OneMinusSrcAlpha,
            depth_write: false,
            ..Shader::DEFAULT
        },
        Shader {
            primary_gradient: PrimaryGradient::Add,
            ..Shader::DEFAULT
        },
        Shader {
            detail_color: DetailColor::Scale,
            ..Shader::DEFAULT
        },
        Shader {
            detail_color: DetailColor::Add,
            ..Shader::DEFAULT
        },
    ];
    let mesh = W3dMesh {
        positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        normals: vec![[0.0, 0.0, 1.0]; 3],
        triangles: vec![[0, 1, 2]; 7],
        shaders: shaders.into(),
        materials: vec![VertexMaterial {
            diffuse: [255, 128, 0],
            emissive: [255, 0, 0],
            ..VertexMaterial::DEFAULT
        }],
        passes: vec![MaterialPass {
            materials: Some(Indexing::One(0)),
            shaders: Indexing::Each(vec![0, 1, 2, 3, 4, 5, 6]),
            colors: None,
            stage: None,
            detail: Some(Stage {
                textures: Some(Indexing::One(Stage::NONE)),
                coordinates: vec![[0.0; 2]; 3],
            }),
        }],
        ..W3dMesh::named("null")
    };
    let mut builder = ModelBuilder::new("null", game_path::model("null").unwrap());
    builder
        .mesh(&mesh, None, &ModelTextures::of([&mesh], &assets))
        .unwrap();
    let document = builder.glb.document();
    let rows: Vec<([f32; 4], AlphaMode, [f32; 3])> = document.meshes[0]
        .primitives
        .iter()
        .map(|primitive| {
            let material = &document.materials[primitive.material.unwrap().value()];
            (
                material.pbr_metallic_roughness.base_color_factor.0,
                *material.alpha_mode.as_ref().unwrap(),
                material.emissive_factor.0,
            )
        })
        .collect();
    // Texturing off draws the vertices' light, as ever. Modulation draws the null vector:
    // black and clear, which an opaque shader shows black, an alpha test discards and a
    // blend by alpha shows as nothing. Addition keeps the light, of alpha 0, which an opaque
    // shader shows whole. The two detail layers are the null vector, blended over their
    // first passes, so the scale makes them black and the add leaves them as they were.
    let half = f32::from(u16::try_from(srgb::light(128)).unwrap()) / 65_536.0;
    let lit = [1.0, half, 0.0, 1.0];
    assert_eq!(
        rows,
        [
            (lit, AlphaMode::Opaque, [1.0, 0.0, 0.0]),
            ([0.0; 4], AlphaMode::Opaque, [0.0; 3]),
            ([0.0; 4], AlphaMode::Mask, [0.0; 3]),
            ([0.0; 4], AlphaMode::Blend, [0.0; 3]),
            ([1.0, half, 0.0, 0.0], AlphaMode::Opaque, [1.0, 0.0, 0.0]),
            ([0.0; 4], AlphaMode::Opaque, [0.0; 3]),
            ([0.0; 4], AlphaMode::Opaque, [0.0; 3]),
            ([0.0; 4], AlphaMode::Blend, [0.0; 3]),
            ([0.0; 4], AlphaMode::Blend, [0.0; 3]),
        ]
    );
    // The same mesh with a pass that names no vertex material: its untextured triangle draws
    // the white one, of no emissive light, where the mesh's own is orange and emits red.
    let mut white = mesh.clone();
    white.passes[0].materials = None;
    let mut builder = ModelBuilder::new("white", game_path::model("white").unwrap());
    builder
        .mesh(&white, None, &ModelTextures::of([&white], &assets))
        .unwrap();
    let document = builder.glb.document();
    let first = document.meshes[0].primitives[0].material.unwrap().value();
    let first = &document.materials[first];
    assert_eq!(
        (
            first.pbr_metallic_roughness.base_color_factor.0,
            first.emissive_factor.0
        ),
        ([1.0; 4], [0.0; 3])
    );
}

#[test]
fn each_pass_and_detail_stage_is_a_layer_over_the_one_before() {
    let FixtureInstall {
        test_dir: _dir,
        install,
    } = FixtureInstall::new();
    let assets = ModelAssets::new(&install);
    let mut builder = ModelBuilder::new("layers", game_path::model("layers").unwrap());
    let stage = |coordinates: Vec<[f32; 2]>| Stage {
        textures: Some(Indexing::One(0)),
        coordinates,
    };
    let pass = |shaders, colors, stage, detail| MaterialPass {
        materials: Some(Indexing::One(0)),
        shaders,
        colors,
        stage,
        detail,
    };
    // A glow of two triangles: its first pass opaque, of `Rock.tga`, by two shaders, whose
    // detail functions scale and add its detail stage; its second pass additive, writing
    // no depth. Each stage has its own coordinates.
    let opaque = |detail_color| Shader {
        detail_color,
        ..Shader::DEFAULT
    };
    let additive = Shader {
        dest_blend: DestBlend::One,
        depth_write: false,
        ..Shader::DEFAULT
    };
    let glow_mesh = W3dMesh {
        positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0; 3]],
        normals: vec![[0.0, 0.0, 1.0]; 4],
        triangles: vec![[0, 1, 2], [2, 1, 3]],
        // `DETAILCOLOR_SCALE` and `DETAILCOLOR_ADD`.
        shaders: vec![
            opaque(DetailColor::Scale),
            opaque(DetailColor::Add),
            additive,
        ],
        textures: vec![Texture {
            name: "Rock.tga".to_owned(),
            flags: 0,
        }],
        passes: vec![
            pass(
                Indexing::Each(vec![0, 1]),
                None,
                Some(stage(vec![[0.0, 0.0]; 4])),
                Some(stage(vec![[0.5, 0.25]; 4])),
            ),
            pass(
                Indexing::One(2),
                None,
                Some(stage(vec![[2.0, 0.0]; 4])),
                None,
            ),
        ],
        ..W3dMesh::named("glow")
    };
    // A fade of one triangle: an opaque first pass of no texture, and a second by alpha,
    // writing no depth, of its own vertex colors and alphas, both of their shaders' texturing
    // off.
    let untextured = Shader {
        texturing: false,
        ..Shader::DEFAULT
    };
    let blended = Shader {
        src_blend: SrcBlend::SrcAlpha,
        dest_blend: DestBlend::OneMinusSrcAlpha,
        depth_write: false,
        ..untextured
    };
    let fade_mesh = W3dMesh {
        positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        normals: vec![[0.0, 0.0, 1.0]; 3],
        triangles: vec![[0, 1, 2]],
        shaders: vec![untextured, blended],
        passes: vec![
            pass(Indexing::One(0), None, None, None),
            pass(
                Indexing::One(1),
                Some(vec![[255, 255, 255, 64]; 3]),
                None,
                None,
            ),
        ],
        ..W3dMesh::named("fade")
    };
    let textures = ModelTextures::of([&glow_mesh, &fade_mesh], &assets);
    builder.mesh(&glow_mesh, None, &textures).unwrap();
    builder.mesh(&fade_mesh, None, &textures).unwrap();
    let document = builder.glb.document();
    let [glow, fade] = [0, 1].map(|at| &document.meshes[at].primitives);
    // Each primitive holds the vertices its own triangles draw, in accessors of its own: the
    // glow's first pass and its detail stage a triangle of three for each shader, its second
    // pass both triangles' four; the fade's each its triangle's three.
    let vertices = |primitives: &[Primitive]| -> Vec<u64> {
        let count = |primitive| {
            let position = attribute(primitive, Semantic::Positions).unwrap();
            document.accessors[position.value()].count.0
        };
        primitives.iter().map(count).collect()
    };
    assert_eq!(vertices(glow), [3, 3, 3, 3, 4]);
    assert_eq!(vertices(fade), [3, 3]);
    let mut positions = places(
        [glow, fade]
            .into_iter()
            .flatten()
            .map(|primitive| &primitive.attributes[&Checked::Valid(Semantic::Positions)]),
    );
    positions.dedup();
    assert_eq!(positions.len(), 7);
    // The glow: its first pass by shader, then its detail stage by shader, then its second
    // pass; each layer's coordinates its own stage's, `V` read as `1 − V`.
    let texcoords: Vec<Vec<f32>> = glow
        .iter()
        .map(|primitive| {
            builder
                .glb
                .floats_of(attribute(primitive, Semantic::TexCoords(0)).unwrap())
        })
        .collect();
    let uv = |u: f32, v: f32, vertices: usize| [u, v].repeat(vertices);
    assert_eq!(
        texcoords,
        [
            uv(0.0, 1.0, 3),
            uv(0.0, 1.0, 3),
            uv(0.5, 0.75, 3),
            uv(0.5, 0.75, 3),
            uv(2.0, 1.0, 4)
        ]
    );
    let triangles: Vec<usize> = glow
        .iter()
        .map(|primitive| {
            let indices = &document.accessors[primitive.indices.unwrap().value()];
            usize::try_from(indices.count.0).unwrap() / 3
        })
        .collect();
    assert_eq!(triangles, [1, 1, 1, 1, 2]);
    assert!(
        glow.iter()
            .all(|primitive| attribute(primitive, Semantic::Colors(0)).is_none())
    );
    // Each layer's material has its extras, of its blend and its depth bias over the one
    // under it: the detail stage's, white and unlit, multiplying for scale and adding for
    // add, 1 up; the second pass's, lit by its white vertex material, additive, 2 up. The
    // first pass's two say all in glTF.
    let document = builder.glb.document();
    let material = |name: &str| {
        let at = document
            .materials
            .iter()
            .position(|material| material.name.as_deref() == Some(name));
        &document.materials[at.unwrap()]
    };
    let extras = |name: &str| extras(material(name));
    let unlit = |name: &str| is_unlit(material(name));
    let layer = |blend, depth_bias| MaterialExtras {
        blend,
        depth_write: false,
        depth_bias,
        wearer: WearerPaint::NONE,
    };
    let materials = places(glow.iter().flat_map(|primitive| &primitive.material));
    assert_eq!(materials, [0, 1, 2, 3, 4]);
    assert_eq!((extras("layers_0"), extras("layers_1")), (None, None));
    assert_eq!(extras("layers_2"), Some(layer(Blend::Multiply, 1)));
    assert_eq!(extras("layers_3"), Some(layer(Blend::Add, 1)));
    assert_eq!(extras("layers_4"), Some(layer(Blend::Add, 2)));
    let lit = ["layers_2", "layers_3", "layers_4"].map(unlit);
    assert_eq!(lit, [true, true, false]);
    // The fade: its first pass of no colors; its second of its own, alpha 64 of 255, by
    // alpha, 1 up.
    assert_eq!(attribute(&fade[0], Semantic::Colors(0)), None);
    let colors = builder
        .glb
        .colors_of(attribute(&fade[1], Semantic::Colors(0)).unwrap());
    assert_eq!(colors, [255, 255, 255, 64].repeat(3));
    assert_eq!(extras("layers_6"), Some(layer(Blend::Alpha, 1)));
    assert!(
        material("layers_6")
            .pbr_metallic_roughness
            .base_color_texture
            .is_none()
    );
    // A detail function no shipped shader uses is refused.
    let mut odd = glow_mesh;
    odd.shaders[0].detail_color = DetailColor::InvScale;
    assert_eq!(
        builder
            .mesh(&odd, None, &ModelTextures::of([&odd], &assets))
            .unwrap_err(),
        ModelError::DetailFunction(DetailColor::InvScale)
    );
}

#[test]
fn an_opaque_mesh_past_the_vertex_cache_takes_its_order_and_a_blended_one_keeps_its_own() {
    let FixtureInstall {
        test_dir: _dir,
        install,
    } = FixtureInstall::new();
    let assets = ModelAssets::new(&install);
    // A zigzag strip of 17 vertices, one more than the cache holds, its last triangle second.
    let mut triangles: Vec<[u32; 3]> = (0..15).map(|at| [at, at + 1, at + 2]).collect();
    let last = triangles.pop().unwrap();
    triangles.insert(1, last);
    let strip = |name: &str, shader| W3dMesh {
        positions: (0..17_u8)
            .map(|at| [f32::from(at), f32::from(at % 2), 0.0])
            .collect(),
        normals: vec![[0.0, 0.0, 1.0]; 17],
        triangles: triangles.clone(),
        shaders: vec![shader],
        ..W3dMesh::named(name)
    };
    let additive = Shader {
        dest_blend: DestBlend::One,
        depth_write: false,
        ..Shader::DEFAULT
    };
    let mut builder = ModelBuilder::new("strips", game_path::model("strips").unwrap());
    let mut indices = |mesh: &W3dMesh| {
        let textures = ModelTextures::of([mesh], &assets);
        let mesh = builder.mesh(mesh, None, &textures).unwrap();
        let primitive = &builder.glb.document().meshes[mesh.value()].primitives[0];
        builder.glb.indices_of(primitive.indices.unwrap())
    };
    // Opaque, the strip runs from end to end; additive, where a later triangle adds over an
    // earlier one, it stays: its first triangle, its last, then its second.
    let along: Vec<u32> = (0..15).flat_map(|at| [at, at + 1, at + 2]).collect();
    assert_eq!(indices(&strip("opaque", Shader::DEFAULT)), along);
    assert_eq!(
        indices(&strip("additive", additive))[..9],
        [0, 1, 2, 3, 4, 5, 1, 2, 6]
    );
}

#[test]
fn an_hlod_of_a_pivot_its_hierarchy_lacks_or_of_two_nodes_of_one_name_is_refused() {
    let FixtureInstall {
        test_dir: _dir,
        install,
    } = FixtureInstall::new();
    let assets = ModelAssets::new(&install);
    let pivot = |name: &str, parent| Pivot {
        name: name.to_owned(),
        parent,
        translation: [0.0; 3],
        rotation: [0.0, 0.0, 0.0, 1.0],
    };
    let hierarchy = Hierarchy {
        name: "h".to_owned(),
        pivots: vec![pivot("root", None), pivot("h.part", Some(0))],
    };
    let mesh = W3dMesh {
        positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        normals: vec![[0.0, 0.0, 1.0]; 3],
        triangles: vec![[0, 1, 2]],
        ..W3dMesh::named("h.part")
    };
    let build = |pivot, mesh: &W3dMesh| {
        let mut builder = ModelBuilder::new("h", game_path::model("h").unwrap());
        let sub = SubObject {
            pivot,
            name: "h.part".to_owned(),
        };
        builder.hlod(
            &hierarchy,
            &[&sub],
            &[Some(mesh)],
            &ModelTextures::of([mesh], &assets),
        )
    };
    assert_eq!(build(2, &mesh).unwrap_err(), ModelError::Pivot);
    let empty = W3dMesh {
        triangles: Vec::new(),
        ..mesh.clone()
    };
    assert_eq!(
        build(1, &empty).unwrap_err(),
        ModelError::Empty("h.part".to_owned())
    );
    // One whose every triangle draws nothing, its corners at one position, is empty too.
    let point = W3dMesh {
        positions: vec![[0.0; 3]; 3],
        ..mesh.clone()
    };
    assert_eq!(
        build(1, &point).unwrap_err(),
        ModelError::Empty("h.part".to_owned())
    );
    // The pivot `h.part` and the sub-object `h.part` are two nodes of one name.
    assert_eq!(
        build(0, &mesh).unwrap_err(),
        ModelError::NodeName("h.part".to_owned())
    );
}

#[test]
fn a_laid_model_draws_a_primitive_of_each_part_as_the_original_draws_a_bridge() {
    let FixtureInstall {
        test_dir: _dir,
        install,
    } = FixtureInstall::new();
    let mesh = LaidMesh {
        positions: vec![
            [0.0, 0.0, 0.0],
            [2.0, 0.0, 0.0],
            [0.0, 0.0, -2.0],
            [2.0, 3.0, -2.0],
        ],
        normals: vec![[0.0, 1.0, 0.0]; 4],
        coordinates: vec![[0.0, 1.0], [1.0, 1.0], [0.0, 0.0], [1.0, 0.0]],
        parts: vec![
            LaidPart {
                texture: "Rock.tga".to_owned(),
                triangles: vec![[0, 1, 2]],
            },
            LaidPart {
                texture: "Gone.tga".to_owned(),
                triangles: vec![[2, 1, 3]],
            },
        ],
    };
    let path = game_path::package_path("client/maps/m/bridges.glb".to_owned()).unwrap();
    let laid = LaidModel::of("bridges_0", path, &mesh, ArtPaths::new(&install)).unwrap();
    let document = laid.glb.document();
    assert_eq!(document.meshes.len(), 1);
    assert_eq!(document.nodes[0].mesh.map(|mesh| mesh.value()), Some(0));
    let parts = &document.meshes[0].primitives;
    assert_eq!(parts.len(), 2);
    // Each part's vertices, in the order its triangles first use them.
    let positions = |at: usize| {
        let positions = attribute(&parts[at], Semantic::Positions).unwrap();
        laid.glb.floats_of(positions)
    };
    assert_eq!(positions(0), [0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, -2.0]);
    assert_eq!(
        positions(1),
        [0.0, 0.0, -2.0, 2.0, 0.0, 0.0, 2.0, 3.0, -2.0]
    );
    let coordinates = attribute(&parts[1], Semantic::TexCoords(0)).unwrap();
    assert_eq!(
        laid.glb.floats_of(coordinates),
        [0.0, 0.0, 1.0, 1.0, 1.0, 0.0]
    );
    // `SC_ALPHA_DETAIL`: alpha tested and blended by alpha, which the one material's extras
    // name, writing its depth, of both sides, white and lit; the texture's file is found, its
    // URI from the map's directory, and the one no archive holds is the missing texture's.
    let rows: Vec<(AlphaMode, bool, [f32; 4], bool)> = (document.materials.iter())
        .map(|material| {
            (
                *material.alpha_mode.as_ref().unwrap(),
                material.double_sided,
                material.pbr_metallic_roughness.base_color_factor.0,
                material.pbr_metallic_roughness.base_color_texture.is_some(),
            )
        })
        .collect();
    assert_eq!(rows[0], (AlphaMode::Blend, true, [1.0; 4], true));
    assert_eq!(
        (rows[1].0, rows[1].1, rows[1].3),
        (AlphaMode::Blend, true, false)
    );
    for material in &document.materials {
        let extras = extras(material).unwrap();
        assert!(
            matches!(extras.blend, Blend::AlphaMask { .. }),
            "{extras:?}"
        );
        assert!(extras.depth_write);
        assert_eq!(extras.wearer, WearerPaint::NONE);
    }
    assert!(
        document
            .materials
            .iter()
            .all(|material| !is_unlit(material))
    );
    assert_eq!(
        document.images[0].uri.as_deref(),
        Some("../../textures/art/textures/rock.ktx2")
    );
    assert_eq!(
        laid.textures,
        BTreeSet::from([ArchivePath::of("Art\\Textures\\Rock.dds")])
    );
    assert_eq!(
        laid.missing_textures,
        BTreeSet::from(["Gone.tga".to_owned()])
    );
    assert_eq!(laid.top, Some(3.0));
    // A model of no triangle is refused.
    let empty = LaidMesh {
        parts: Vec::new(),
        ..mesh
    };
    let path = game_path::package_path("client/maps/m/bridges.glb".to_owned()).unwrap();
    assert_eq!(
        LaidModel::of("bridges_0", path, &empty, ArtPaths::new(&install)).unwrap_err(),
        ModelError::Empty("bridges_0".to_owned())
    );
}
