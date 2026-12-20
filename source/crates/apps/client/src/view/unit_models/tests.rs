use std::f32::consts::FRAC_PI_2;
use std::path::Path;
use std::time::Duration;

use bevy::asset::Assets;
use bevy::asset::io::memory::{Dir, MemoryAssetReader};
use bevy::asset::io::{AssetSourceBuilder, AssetSourceId};
use bevy::asset::{Asset, AssetApp, AssetPath, LoadState, RenderAssetUsages};
use bevy::ecs::change_detection::{DetectChanges, Ref};
use bevy::ecs::system::In;
use bevy::ecs::world::World;
use bevy::gltf::{Gltf, GltfMesh, GltfPlugin};
use bevy::image::{CompressedImageFormats, Image, ImageLoader};
use bevy::mesh::{Indices, Mesh, MeshPlugin};
use bevy::world_serialization::{WorldAssetRoot, WorldSerializationPlugin};
use campfire_client_files::{
    ClientModel, ClientObjects, ClientUnits, ClientUnitsFields, ColorsFile, LookVariant,
    ModelScale, ObjectLook, SwayFrame, SwayLookFields,
};
use campfire_common::PlayerSlot;
use campfire_math::Num;
use campfire_store::InputFile;
use campfire_units::{HeightGrid, Owner};
use campfire_values::{PackagePath, TagSet, Team};
use campfire_vision::Vision;

use super::*;
use crate::test_app;
use crate::view::file_material::Factors;
use crate::view::match_colors::ColorSources;
use crate::view::unit_looks::look_model::TurretAt;
use crate::view::unit_looks::state_barrels::{BarrelAt, FlashAt};
use crate::view::unit_models::dressed::{BarrelNodes, FlashNodes};
use crate::view::wearer::Wearer;

/// Two materials as the import writes them, each rough, not metallic and of a specular factor
/// of 0, the second unlit and of extras: an additive blend, no depth write, 2 up; and a
/// triangle of each, whose scene holds its material.
const MATERIALS: &str = r#"{"asset":{"version":"2.0","generator":"campfire-import"},
"extensionsUsed":["CAMPFIRE_material_extras","KHR_materials_specular","KHR_materials_unlit"],
"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"mesh":0}],
"meshes":[{"primitives":[{"attributes":{"POSITION":0},"material":1},
{"attributes":{"POSITION":0},"material":0}]}],
"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0.0,0.0,0.0],
"max":[0.0,0.0,0.0]}],"bufferViews":[{"buffer":0,"byteLength":36}],
"buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"}],
"materials":[
{"name":"m_0","pbrMetallicRoughness":{"baseColorFactor":[1.0,0.5,0.0,1.0],"metallicFactor":0.0,
"roughnessFactor":1.0},"emissiveFactor":[0.0,0.0,0.0],"alphaMode":"OPAQUE","doubleSided":false,
"extensions":{"KHR_materials_specular":{"specularFactor":0.0}}},
{"name":"m_1","pbrMetallicRoughness":{"baseColorFactor":[1.0,1.0,1.0,1.0],"metallicFactor":0.0,
"roughnessFactor":1.0},"emissiveFactor":[0.0,0.0,0.0],"alphaMode":"BLEND","doubleSided":true,
"extensions":{"KHR_materials_specular":{"specularFactor":0.0},"KHR_materials_unlit":{},
"CAMPFIRE_material_extras":{"blend":{"mode":"add"},"depth_write":false,"depth_bias":2}}}]}"#;

#[test]
fn a_model_s_meshes_take_its_paint_s_tag_and_follow_its_unit_s_team_and_hiding() {
    // Red for team 0 and blue for team 1: a model of team 0's unit tags its mesh, two levels
    // down, with the first place, 1, and leaves a node of no mesh untagged; its unit moved to
    // team 1, the second place; hiding, the top bit too, and shown again, that bit alone gone.
    let mut app = App::new();
    let teams = ColorsFile::new(vec![[255, 0, 0], [0, 0, 255]], None).unwrap();
    app.insert_resource(MatchColors::new(ColorSources {
        file: teams,
        player_slots: 2,
        ..ColorSources::default()
    }));
    app.add_systems(
        Update,
        (
            UnitModelsPlugin::follow_wearers,
            UnitModelsPlugin::follow_hiding,
            UnitModelsPlugin::repaint,
        )
            .chain(),
    );
    let world = app.world_mut();
    let unit = world.spawn((Team::new(0), UnitTags::default())).id();
    let root = world.spawn(DrawingOf(unit)).id();
    let shown = TagSet::default();
    let model = world
        .spawn((Paint::of(Wearer::Team(Team::new(0)), shown), ChildOf(root)))
        .id();
    let node = world.spawn(ChildOf(model)).id();
    let mesh = world
        .spawn((Mesh3d::default(), MeshTag::new(0), ChildOf(node)))
        .id();
    app.update();
    let tag = |app: &App, entity| app.world().get::<MeshTag>(entity).map(|tag| tag.value);
    assert_eq!((tag(&app, mesh), tag(&app, node)), (Some(1), None));
    app.world_mut().entity_mut(unit).insert(Team::new(1));
    app.update();
    assert_eq!(tag(&app, mesh), Some(2));
    assert_eq!(
        app.world().get::<Paint>(model),
        Some(&Paint::of(Wearer::Team(Team::new(1)), shown))
    );
    // Owned by player slot 1, it wears that player's color, the second after the two teams'.
    let owner = Owner::new(PlayerSlot::new(1));
    app.world_mut().entity_mut(unit).insert(owner);
    app.update();
    assert_eq!(tag(&app, mesh), Some(4));
    app.world_mut().entity_mut(unit).remove::<Owner>();
    app.world_mut().entity_mut(unit).insert(Team::new(1));
    let hiding = TagSet::from([Vision::HIDING.tag()]);
    let tags = |tags| UnitTags {
        tags,
        ..UnitTags::default()
    };
    app.world_mut().entity_mut(unit).insert(tags(hiding));
    app.update();
    assert_eq!(tag(&app, mesh), Some(2 | (1 << 31)));
    assert_eq!(
        app.world().get::<Paint>(model).map(|paint| paint.opacity),
        Some(Opacity::Half)
    );
    app.world_mut().entity_mut(unit).insert(tags(shown));
    app.update();
    assert_eq!(tag(&app, mesh), Some(2));
}

/// An app of Bevy's glTF loader and the import's extras, of `text` at `model.gltf`.
fn gltf_app(text: &str) -> App {
    let dir = Dir::default();
    dir.insert_asset_text(Path::new("model.gltf"), text);
    app_of(dir)
}

/// An app of Bevy's glTF loader and the import's extras, whose default source is `dir`.
fn app_of(dir: Dir) -> App {
    let reader = MemoryAssetReader { root: dir };
    let source = AssetSourceBuilder::new(move || Box::new(reader.clone()));
    let mut app = test_app::assets_with(AssetSourceId::Default, source);
    app.add_plugins((WorldSerializationPlugin, MeshPlugin, GltfPlugin::default()));
    app.init_asset::<FileMaterial>();
    app.init_asset::<AnimationClip>();
    app.init_asset::<ClipTiming>();
    app.world_mut()
        .resource_mut::<GltfExtensionHandlers>()
        .0
        .write_blocking()
        .push(Box::new(ExtrasHandler));
    app.finish();
    app.cleanup();
    app
}

/// Updates `app` until the asset of `handle` loads.
fn wait<A: Asset>(app: &mut App, handle: &Handle<A>) {
    let server = app.world().resource::<AssetServer>().clone();
    for _ in 0..10_000 {
        app.update();
        match server.load_state(handle) {
            LoadState::Loaded => return,
            LoadState::Failed(error) => panic!("{error}"),
            _ => {}
        }
    }
    panic!("the asset loads");
}

/// An app of Bevy's glTF loader and the import's extras that loaded `text` as `model.gltf`, and
/// the handle of its glTF.
fn loaded(text: &str) -> (App, Handle<Gltf>) {
    let mut app = gltf_app(text);
    let model: Handle<Gltf> = app.world().resource::<AssetServer>().load("model.gltf");
    wait(&mut app, &model);
    (app, model)
}

#[test]
fn a_model_s_textures_load_for_the_gpu_alone_and_its_meshes_for_both_worlds() {
    // The tank the import's test pins, whose hull's second primitive is of a texture, beside its
    // models' folder.
    let fixtures = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures"));
    let fixture = |name: &str| InputFile::read(&fixtures.join(name), 1 << 14).unwrap();
    let dir = Dir::default();
    dir.insert_asset(Path::new("models/tank.glb"), fixture("tank.glb"));
    let texture = Path::new("textures/art/textures/rock.ktx2");
    dir.insert_asset(texture, fixture("rgba.ktx2"));
    let mut app = app_of(dir);
    app.init_asset::<Image>();
    app.register_asset_loader(ImageLoader::new(CompressedImageFormats::NONE));
    let server = app.world().resource::<AssetServer>().clone();
    let path = AssetPath::from("models/tank.glb#Scene0");
    let scene = ModelScenes::default().scene(&path, &server);
    // The texture loads apart from its model, after it or before.
    let loaded = |app: &App| {
        let textures = app.world().resource::<Assets<Image>>().len();
        server.is_loaded_with_dependencies(&scene) && textures > 0
    };
    let mut frames = 0..10_000;
    while !loaded(&app) {
        frames.next().expect("the scene loads, and its texture");
        app.update();
    }
    let images = app.world().resource::<Assets<Image>>();
    let usages: Vec<_> = images.iter().map(|(_, image)| image.asset_usage).collect();
    assert_eq!(usages, [RenderAssetUsages::RENDER_WORLD]);
    let meshes = app.world().resource::<Assets<Mesh>>();
    let usages: Vec<_> = meshes.iter().map(|(_, mesh)| mesh.asset_usage).collect();
    assert_eq!(usages, [RenderAssetUsages::all(); 5]);
}

#[test]
fn bevy_s_gltf_loader_reads_the_import_s_model_each_primitive_a_mesh_of_16_bit_indices() {
    // The tank the import's test pins: its hull's two primitives, of the untextured triangle and
    // the textured one, each a mesh of the three vertices it draws of the hull's four; its
    // turret's triangle of three, without the vertex no triangle draws; its flash's and its
    // skin's of three. Every index is 16 bits.
    let fixtures = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures"));
    let dir = Dir::default();
    let tank = InputFile::read(&fixtures.join("tank.glb"), 1 << 14).unwrap();
    dir.insert_asset(Path::new("tank.glb"), tank);
    let mut app = app_of(dir);
    let model: Handle<Gltf> = app.world().resource::<AssetServer>().load("tank.glb");
    wait(&mut app, &model);
    let world = app.world();
    let model = world.resource::<Assets<Gltf>>().get(&model).unwrap();
    let primitives = |name: &str| -> Vec<(usize, Option<usize>)> {
        let mesh = world
            .resource::<Assets<GltfMesh>>()
            .get(&model.named_meshes[name]);
        let primitives = mesh.unwrap().primitives.iter().map(|primitive| {
            let mesh = world
                .resource::<Assets<Mesh>>()
                .get(&primitive.mesh)
                .unwrap();
            let narrow = match mesh.indices() {
                Some(Indices::U16(indices)) => Some(indices.len()),
                _ => None,
            };
            (mesh.count_vertices(), narrow)
        });
        primitives.collect()
    };
    assert_eq!(primitives("tank.hull"), [(3, Some(3)), (3, Some(3))]);
    assert_eq!(primitives("tank.turret"), [(3, Some(3))]);
    assert_eq!(primitives("tank.flash"), [(3, Some(3))]);
    assert_eq!(primitives("tank.skin"), [(3, Some(3))]);
    // The flash's positions, at an offset of the view every position shares: W3D's (1, 0, 0)
    // and (0, 1, 0), `(x, y, z)` as `(x, z, −y)`.
    let flash = world
        .resource::<Assets<GltfMesh>>()
        .get(&model.named_meshes["tank.flash"]);
    let flash = world
        .resource::<Assets<Mesh>>()
        .get(&flash.unwrap().primitives[0].mesh);
    let positions = flash.unwrap().attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
    assert_eq!(
        positions.as_float3().unwrap(),
        [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]]
    );
}

#[test]
fn a_model_that_replaces_another_shows_as_it_is_dressed_and_a_new_state_hides_again() {
    // A model of a root pivot, its hull, and an arm on it of its flag, the flag hidden.
    let named = MATERIALS.replace(
        r#""scenes":[{"nodes":[0]}],"nodes":[{"mesh":0}],"#,
        concat!(
            r#""scenes":[{"nodes":[0]}],"nodes":[{"name":"root","children":[1,2]},"#,
            r#"{"name":"hull","mesh":0},{"name":"arm","children":[3]},{"name":"flag","mesh":0}],"#,
        ),
    );
    let (mut app, model) = loaded(&named);
    let teams = ColorsFile::new(vec![[255, 0, 0]], None).unwrap();
    app.insert_resource(MatchColors::new(ColorSources {
        file: teams,
        player_slots: 2,
        ..ColorSources::default()
    }));
    // Its looks name its flag, its hull and a mast it holds none of, at places 0, 1 and 2.
    let mut scenes = LookScenes::default();
    let look = scenes.naming("model.gltf#Scene0", &["flag", "hull", "mast"]);
    app.insert_resource(scenes);
    app.add_observer(UnitModelsPlugin::dress);
    app.add_systems(
        Update,
        (UnitModelsPlugin::redress, UnitModelsPlugin::repaint),
    );
    app.register_type::<MeshMaterial3d<FileMaterial>>();
    let scene = app
        .world()
        .resource::<Assets<Gltf>>()
        .get(&model)
        .unwrap()
        .scenes[0]
        .clone();
    let nodes = |hide: &[usize]| LookNodes::hiding(look, hide);
    // A model of the state before, shown, and the one of the new state, hidden as it loads.
    let world = app.world_mut();
    let root = world.spawn(Visibility::default()).id();
    let before = world.spawn(ChildOf(root)).id();
    let after = world
        .spawn((
            WorldAssetRoot(scene),
            nodes(&[0]),
            Paint::default(),
            Visibility::Hidden,
            Replaces(before),
            ChildOf(root),
        ))
        .id();
    let node = |app: &App, name: &str| {
        let world = app.world();
        let mut below = vec![after];
        while let Some(node) = below.pop() {
            if world
                .get::<Name>(node)
                .is_some_and(|named| named.as_str() == name)
            {
                return Some(node);
            }
            below.extend(world.get::<Children>(node).into_iter().flatten());
        }
        None
    };
    for _ in 0..100 {
        app.update();
        if node(&app, "flag").is_some() {
            break;
        }
    }
    app.update();
    // Dressed, it shows, and the one before goes; its flag is hidden.
    let world = app.world();
    assert!(world.get_entity(before).is_err());
    assert_eq!(world.get::<Visibility>(after), Some(&Visibility::Inherited));
    assert!(world.get::<Replaces>(after).is_none());
    let [hull, flag] = ["hull", "flag"].map(|name| node(&app, name).unwrap());
    let visibility = |app: &App, node| app.world().get::<Visibility>(node).copied();
    assert_eq!(visibility(&app, flag), Some(Visibility::Hidden));
    // Its dressing found its nodes of each name once, the flag's at place 0, the hull's at 1 and
    // none at 2; and each of its four meshes, two primitives a node, holds the tag of no paint,
    // 0, written in the scene's own component.
    let found = app.world().get::<Dressed>(after).unwrap().clone();
    assert_eq!(found.hidden, [flag]);
    let at = |name: &str| {
        let scenes = app.world().resource::<LookScenes>();
        scenes.place(look, name).unwrap()
    };
    assert_eq!(found.nodes_at(at("flag")), [flag]);
    assert_eq!(found.nodes_at(at("hull")), [hull]);
    assert_eq!(found.nodes_at(at("mast")), []);
    let meshes: Vec<Entity> = [hull, flag]
        .into_iter()
        .flat_map(|node| app.world().get::<Children>(node).unwrap().to_vec())
        .collect();
    let tags = |app: &App| {
        let tag = |&mesh: &Entity| app.world().get::<MeshTag>(mesh).map(|tag| tag.value);
        meshes.iter().map(tag).collect::<Vec<_>>()
    };
    assert_eq!(tags(&app), [Some(0); 4]);
    // A new state of the same model, kept, hides its hull and shows its flag, in the next
    // frame: the nodes it found stay, and the hull's and the flag's are the only nodes whose
    // visibility is written.
    let written = |app: &mut App| {
        let since = app.world_mut().change_tick();
        app.update();
        let world = app.world_mut();
        let now = world.change_tick();
        let mut nodes = world.query::<(Entity, Ref<'_, Visibility>)>();
        let mut written: Vec<Entity> = nodes
            .iter(world)
            .filter(|(_, held)| held.last_changed().is_newer_than(since, now))
            .map(|(node, _)| node)
            .collect();
        written.sort();
        written
    };
    let sorted = |mut nodes: Vec<Entity>| {
        nodes.sort();
        nodes
    };
    app.world_mut().entity_mut(after).insert(nodes(&[1]));
    assert_eq!(written(&mut app), sorted(vec![hull, flag]));
    assert_eq!(visibility(&app, flag), Some(Visibility::Inherited));
    assert_eq!(visibility(&app, hull), Some(Visibility::Hidden));
    let kept = app.world().get::<Dressed>(after).unwrap();
    assert_eq!((&kept.nodes, &kept.hidden), (&found.nodes, &vec![hull]));
    // The same hidden nodes given again write none.
    app.world_mut().entity_mut(after).insert(nodes(&[1]));
    assert_eq!(written(&mut app), Vec::<Entity>::new());
    // A shot of the same look, which hides none of its names now, shows the hull by the nodes
    // found as it was dressed, and its flag stays shown.
    app.world_mut().entity_mut(after).insert(nodes(&[]));
    assert_eq!(written(&mut app), [hull]);
    assert_eq!(visibility(&app, hull), Some(Visibility::Inherited));
    assert_eq!(visibility(&app, flag), Some(Visibility::Inherited));
    let dressed = app.world().get::<Dressed>(after).unwrap();
    assert!(dressed.hidden.is_empty());
    // A new paint, team 0's, tags each mesh in place, in the frame it changes: 1, the first
    // place of a team, each mesh in the table it stood in.
    let tables = |app: &App| {
        let table = |&mesh: &Entity| app.world().entity(mesh).archetype().id();
        meshes.iter().map(table).collect::<Vec<_>>()
    };
    let before = tables(&app);
    app.world_mut()
        .entity_mut(after)
        .insert(Paint::of(Wearer::Team(Team::new(0)), TagSet::default()));
    app.update();
    assert_eq!(tags(&app), [Some(1); 4]);
    assert_eq!(tables(&app), before);
    // Its hierarchy: the root pivot plays its clips, the root's own mesh is its hull, the arm's
    // its flag; each pivot is a target by the names from the root to it.
    let [root, arm] = ["root", "arm"].map(|name| node(&app, name).unwrap());
    let pivots = app.world().get::<Dressed>(after).unwrap().pivots.clone();
    let meshes = |pivot: &str, meshes: Vec<Entity>| PivotMeshes {
        pivot: pivot.to_owned(),
        meshes,
    };
    assert_eq!(
        pivots,
        Some(ModelPivots {
            player: root,
            meshes: vec![meshes("root", vec![hull]), meshes("arm", vec![flag])],
        })
    );
    assert!(app.world().get::<AnimationPlayer>(root).is_some());
    let target = |path: &[&'static str]| {
        let names: Vec<Name> = path.iter().map(|&name| Name::new(name)).collect();
        AnimationTargetId::from_names(names.iter())
    };
    assert_eq!(
        app.world().get::<AnimationTargetId>(root),
        Some(&target(&["root"]))
    );
    assert_eq!(
        app.world().get::<AnimationTargetId>(arm),
        Some(&target(&["root", "arm"]))
    );
    assert_eq!(
        app.world().get::<AnimatedBy>(arm).map(|by| by.0),
        Some(root)
    );
    assert!(app.world().get::<AnimationTargetId>(hull).is_none());
}

#[test]
fn the_imports_materials_load_rough_of_no_reflectance_unlit_and_of_extras_where_they_say() {
    let (app, model) = loaded(MATERIALS);
    let server = app.world().resource::<AssetServer>().clone();
    let world = app.world();
    let gltf = world.resource::<Assets<Gltf>>().get(&model).unwrap();
    let materials = world.resource::<Assets<GltfMaterial>>();
    // Each rough, not metallic, of a reflectance half its specular factor of 0, which is 0;
    // the second unlit.
    let read: Vec<(f32, f32, f32, bool)> = gltf
        .materials
        .iter()
        .map(|handle| {
            let material = materials.get(handle).unwrap();
            let lighting = (material.metallic, material.perceptual_roughness);
            (lighting.0, lighting.1, material.reflectance, material.unlit)
        })
        .collect();
    assert_eq!(read, [(0.0, 1.0, 0.0, false), (0.0, 1.0, 0.0, true)]);
    // Each has its file material as the model loads, which its triangle draws by: the second
    // of its extras over its glTF material; the first, of no extras, opaque and writing depth
    // as Bevy draws its alpha mode.
    let files = world.resource::<Assets<FileMaterial>>();
    let file = |at: usize| {
        let handle = server.get_handle::<FileMaterial>(format!("model.gltf#Material{at}/file"))?;
        files.get(&handle)
    };
    let plain = file(0).unwrap();
    assert_eq!(
        (plain.extension.factors, plain.extension.depth_write),
        (Factors::Replace, true)
    );
    let flash = file(1).unwrap();
    assert_eq!(
        (flash.extension.factors, flash.extension.depth_write),
        (Factors::Add, false)
    );
    assert_eq!((flash.base.depth_bias, flash.base.unlit), (2.0, true));
}

#[test]
fn each_client_object_stands_still_on_the_ground_turned_and_at_its_models_scales() {
    let mut app = test_app::assets();
    // Ground 8 samples high everywhere, a step of 0.5 m: 4 m under every point.
    let grid = HeightGrid::new(
        [Num::int(-10), Num::int(-10)],
        Num::int(10),
        Num::from_bits(1 << (Num::FRAC_BITS - 1)),
        4,
        vec![8; 16],
    )
    .unwrap();
    let name = |text: &str| DeclaredName::new(text).unwrap();
    let model = |path: &str, scale: f32, hide: &[&str]| ClientModel {
        rounds: Vec::new(),
        stock: Vec::new(),
        model: PackagePath::parse(path).unwrap(),
        scale: ModelScale::new(scale).unwrap(),
        hide: hide.iter().map(|&node| node.to_owned()).collect(),
        top: None,
        upgrades: Vec::new(),
        bone: None,
    };
    // An oak of two models, one at 1.5 and one hiding its stump, that sways; a bush of one.
    let sway = SwayLook::new(SwayLookFields {
        toward: [Num::ONE, Num::ZERO],
        frame: SwayFrame::World,
        lean: Num::ONE,
        swing: Num::ONE,
        period_s: Num::ONE,
        spread: Num::ONE,
    })
    .unwrap();
    let objects = BTreeMap::from([
        (
            name("oak"),
            ObjectLook {
                sway: Some(sway),
                ..ObjectLook::new(vec![
                    model("client/models/oak.glb", 1.5, &[]),
                    model("client/models/leaves.glb", 1.0, &["leaves.stump"]),
                ])
            },
        ),
        (
            name("bush"),
            ObjectLook {
                variants: vec![LookVariant {
                    conditions: vec![name("snow")],
                    models: vec![model("client/models/bush_snow.glb", 2.0, &[])],
                }],
                ..ObjectLook::new(vec![model("client/models/bush.glb", 1.0, &[])])
            },
        ),
    ]);
    let looks = ClientUnits::new(ClientUnitsFields {
        objects,
        ..ClientUnitsFields::default()
    })
    .unwrap();
    // On a snowy map, the oak at (3, −2), 1 m up, turned 90°; the bush at the origin, in the
    // map's snow, and one at (−5, 0) in its own clear weather; and a ghost, whose look the
    // package lacks.
    let object = |look: &str, x: i64, z: i64, height: i64, angle: i64| ClientObject {
        look: name(look),
        position: [Num::int(x), Num::int(z)],
        height: Num::int(height),
        angle: Num::int(angle),
        conditions: None,
    };
    let clear = ClientObject {
        conditions: Some(vec![]),
        ..object("bush", -5, 0, 0, 0)
    };
    app.insert_resource(GroundHeights::of(grid, None));
    let data = ClientLoad {
        objects: ClientObjects {
            objects: vec![
                object("oak", 3, -2, 1, 90),
                object("bush", 0, 0, 0, 0),
                clear,
                object("ghost", 1, 1, 0, 0),
            ],
        },
        map_conditions: vec![name("snow")],
        ..ClientLoad::of_looks([looks])
    };
    app.insert_resource(data);
    app.init_resource::<ModelScenes>();
    app.init_resource::<LookScenes>();
    app.add_systems(Startup, UnitModelsPlugin::place_objects);
    app.update();
    let world = app.world_mut();
    let mut roots = world.query_filtered::<(&Transform, &Children), With<StillObject>>();
    let mut placed: Vec<(Transform, Vec<(Transform, LookNodes)>)> = roots
        .iter(world)
        .map(|(transform, children)| {
            let models = children
                .iter()
                .map(|child| {
                    let model = world.entity(*child);
                    assert!(model.get::<WorldAssetRoot>().is_some());
                    (
                        *model.get::<Transform>().unwrap(),
                        *model.get::<LookNodes>().unwrap(),
                    )
                })
                .collect();
            (*transform, models)
        })
        .collect();
    placed.sort_by(|a, b| a.0.translation.x.total_cmp(&b.0.translation.x));
    // The clear bush and the snowy one at the ground's 4 m, unturned, of their own model and of
    // the snow's; the oak at 4 + 1 = 5 m, turned a quarter about y; each model at its own scale,
    // with the nodes its look hides; the ghost is none.
    let scenes = world.resource::<LookScenes>();
    let scaled = |scale: f32| Transform::from_scale(Vec3::splat(scale));
    // Each model's scale and the names of the nodes its look hides.
    let models = |models: &[(Transform, LookNodes)]| -> Vec<(Transform, Vec<&str>)> {
        let hidden = |&(scale, nodes): &(Transform, LookNodes)| (scale, nodes.hidden(scenes));
        models.iter().map(hidden).collect()
    };
    assert_eq!(placed.len(), 3);
    assert_eq!(placed[0].0, Transform::from_xyz(-5.0, 4.0, 0.0));
    assert_eq!(models(&placed[0].1), [(scaled(1.0), vec![])]);
    assert_eq!(placed[1].0, Transform::from_xyz(0.0, 4.0, 0.0));
    assert_eq!(models(&placed[1].1), [(scaled(2.0), vec![])]);
    let oak = placed[2].0;
    assert_eq!(oak.translation, Vec3::new(3.0, 5.0, -2.0));
    assert!(
        oak.rotation
            .abs_diff_eq(Quat::from_rotation_y(90.0_f32.to_radians()), 1e-6)
    );
    assert_eq!(
        models(&placed[2].1),
        [(scaled(1.5), vec![]), (scaled(1.0), vec!["leaves.stump"])]
    );
    // The oak sways from its turn at rest, by the first factors the objects' dice draw; the bush
    // sways none.
    let mut sways = world.query::<(&Transform, &ObjectSway, &DrawingSway)>();
    let sways: Vec<(Transform, ObjectSway, DrawingSway)> = sways
        .iter(world)
        .map(|(&at, &object, &sway)| (at, object, sway))
        .collect();
    let mut dice = ViewDice::new(UnitModelsPlugin::SWAY_SEED);
    let rest = ObjectSway { rest: oak.rotation };
    assert_eq!(sways, [(oak, rest, DrawingSway::new(&sway, &mut dice))]);
}

#[test]
fn a_models_nodes_of_each_name_are_one_run_by_the_names_place() {
    // A scene of four names, whose spawned model holds two nodes of the name at place 2, one of
    // the name at 0 and none of the others, met in no order: each name's nodes, in the order
    // met, and no node past its names.
    let mut world = World::new();
    let [first, second, third] = [(); 3].map(|()| world.spawn_empty().id());
    let mut scenes = LookScenes::default();
    let scene = scenes.naming("tank.glb#Scene0", &["hull", "decal", "flash", "mast"]);
    let at = |name: &str| scenes.place(scene, name).unwrap();
    let mut placed = [
        (at("flash"), first),
        (at("hull"), second),
        (at("flash"), third),
    ];
    let dressed = Dressed::naming(4, &mut placed);
    assert_eq!(dressed.nodes_at(at("hull")), [second]);
    assert_eq!(dressed.nodes_at(at("decal")), []);
    assert_eq!(dressed.nodes_at(at("flash")), [first, third]);
    assert_eq!(dressed.nodes_at(at("mast")), []);
    assert_eq!(dressed.nodes.at(4), []);
    let of = |hide: &[usize]| -> Vec<Entity> {
        let mask = NodeMask::of(hide.iter().copied());
        dressed.nodes.of_mask(mask).collect()
    };
    assert_eq!(of(&[0, 1, 2]), [second, first, third]);
    assert_eq!(of(&[1, 3, 200]), []);
    // A barrel whose bone is `hull` and whose flash is `flash`, shown 100 ms: its shot plays at
    // the first node of its bone's name and shows every node of its flash's; a barrel of a name
    // the model holds no node of plays at none, and one of neither names none.
    let time = Duration::from_millis(100);
    let barrel = |bone: Option<&str>, flash: Option<&str>| BarrelAt {
        bone: bone.map(at),
        flash: flash.map(|node| FlashAt {
            node: at(node),
            time,
        }),
    };
    let shows = |nodes: &'static [Entity]| Some(FlashNodes { nodes, time });
    let fired = dressed.barrel(barrel(Some("flash"), Some("flash")));
    assert_eq!(fired.bone, Some(first));
    assert_eq!(
        fired.flash.map(|flash| flash.nodes.to_vec()),
        Some(vec![first, third])
    );
    assert_eq!(fired.flash.map(|flash| flash.time), Some(time));
    let bare = BarrelNodes {
        bone: None,
        flash: shows(&[]),
    };
    assert_eq!(dressed.barrel(barrel(Some("mast"), Some("decal"))), bare);
    let none = BarrelNodes {
        bone: None,
        flash: None,
    };
    assert_eq!(dressed.barrel(barrel(None, None)), none);
    // A name its looks come to name after it was dressed reads as none of its nodes.
    let late = scenes.naming("tank.glb#Scene0", &["turret"]);
    assert_eq!(late, scene);
    assert_eq!(dressed.nodes_at(scenes.place(scene, "turret").unwrap()), []);
}

#[test]
fn each_model_turns_the_turret_nodes_its_own_scene_holds_and_they_go_with_it() {
    // A look whose turret turns `Turret` by its angle and `Barrel` by its pitch, of two models:
    // the first holds `Turret`, the second `Barrel`, and a third model holds neither.
    let file = |nodes: &str| {
        let before = r#""scenes":[{"nodes":[0]}],"nodes":[{"mesh":0}],"#;
        MATERIALS.replace(
            before,
            &format!(r#""scenes":[{{"nodes":[0]}}],"nodes":[{nodes}],"#),
        )
    };
    let named = |name: &str| {
        file(&format!(
            r#"{{"name":"root","children":[1]}},{{"name":"{name}","mesh":0}}"#
        ))
    };
    let dir = Dir::default();
    dir.insert_asset_text(Path::new("turret.gltf"), &named("Turret"));
    dir.insert_asset_text(Path::new("barrel.gltf"), &named("Barrel"));
    dir.insert_asset_text(Path::new("plain.gltf"), &named("Hull"));
    let mut app = app_of(dir);
    let teams = ColorsFile::new(vec![[255, 0, 0]], None).unwrap();
    app.insert_resource(MatchColors::new(ColorSources {
        file: teams,
        player_slots: 2,
        ..ColorSources::default()
    }));
    app.register_type::<MeshMaterial3d<FileMaterial>>();
    app.add_observer(UnitModelsPlugin::dress);
    app.add_systems(Update, UnitModelsPlugin::turn_turrets);
    let mut scenes = LookScenes::default();
    let mut look = |app: &mut App, file: &str| {
        let server = app.world().resource::<AssetServer>().clone();
        let gltf: Handle<Gltf> = server.load(file.to_owned());
        wait(app, &gltf);
        let handle = app
            .world()
            .resource::<Assets<Gltf>>()
            .get(&gltf)
            .unwrap()
            .scenes[0]
            .clone();
        let scene = scenes.naming(&format!("{file}#Scene0"), &["Turret", "Barrel"]);
        let nodes = LookNodes {
            turret: TurretAt {
                angle: scenes.place(scene, "Turret"),
                pitch: scenes.place(scene, "Barrel"),
            },
            ..LookNodes::hiding(scene, &[])
        };
        (WorldAssetRoot(handle), nodes, Paint::default())
    };
    let [turret, barrel, plain] =
        ["turret.gltf", "barrel.gltf", "plain.gltf"].map(|file| look(&mut app, file));
    app.insert_resource(scenes);
    let world = app.world_mut();
    let aim = TurretAim::of(Num::int(90), Num::int(10));
    let unit = world.spawn(aim).id();
    let root = world.spawn((DrawingOf(unit), Visibility::default())).id();
    let first = world.spawn((turret, ChildOf(root))).id();
    let second = world.spawn((barrel, ChildOf(root))).id();
    for _ in 0..100 {
        app.update();
        let dressed = |model| app.world().get::<Dressed>(model).is_some();
        if dressed(first) && dressed(second) {
            break;
        }
    }
    app.update();
    // Each model holds the node of its own scene, and both turn: the turret a quarter about its
    // up, the barrel 10° about its side, each from its rest, no turn.
    let nodes = |app: &App, model| *app.world().get::<TurretNodes>(model).unwrap();
    let [turns, pitches] = [nodes(&app, first), nodes(&app, second)];
    assert!(turns.pitch.is_none() && pitches.angle.is_none());
    let rotation = |app: &App, node: TurretNode| {
        assert_eq!(node.base, Quat::IDENTITY);
        app.world().get::<Transform>(node.node).unwrap().rotation
    };
    let turned = rotation(&app, turns.angle.unwrap());
    assert!(turned.abs_diff_eq(Quat::from_rotation_y(FRAC_PI_2), 1e-6));
    let pitched = rotation(&app, pitches.pitch.unwrap());
    assert!(pitched.abs_diff_eq(Quat::from_rotation_z(10_f32.to_radians()), 1e-6));
    assert!(app.world().get::<TurretNodes>(root).is_none());
    // A state whose one model holds neither node takes their place: no turret's nodes remain,
    // on a model or on the drawing.
    let world = app.world_mut();
    world.entity_mut(first).despawn();
    world.entity_mut(second).despawn();
    let third = world.spawn((plain, ChildOf(root))).id();
    for _ in 0..100 {
        app.update();
        if app.world().get::<Dressed>(third).is_some() {
            break;
        }
    }
    app.update();
    assert!(app.world().get::<Dressed>(third).is_some());
    let world = app.world_mut();
    let mut held = world.query::<&TurretNodes>();
    assert_eq!(held.iter(world).count(), 0);
}

/// Turns each turret's nodes to `aim`, as the drawings' turn does each frame.
fn turned(
    In(aim): In<TurretAim>,
    mut drawings: Query<'_, '_, &mut TurretNodes>,
    mut nodes: Query<'_, '_, &mut Transform>,
) {
    for mut turret in &mut drawings {
        turret.turn(aim, &mut nodes);
    }
}

#[test]
fn a_turrets_nodes_turn_about_their_own_up_and_side_from_their_rest_or_their_clips_pose() {
    // A turret node at rest tilted 10° about x, turned 90°: a quarter turn about its own up
    // after the tilt, so its forward, +x, points along the tilted −z. Its elevation at rest
    // turned 90° about up, raised 30°: about its own side, its forward rises 30° along −z.
    let tilt = Quat::from_rotation_x(10_f32.to_radians());
    let quarter = Quat::from_rotation_y(FRAC_PI_2);
    let mut world = World::new();
    let [turret, elevation] =
        [tilt, quarter].map(|rotation| world.spawn(Transform::from_rotation(rotation)).id());
    world.spawn(TurretNodes {
        angle: Some(TurretNode::at_rest(turret, tilt)),
        pitch: Some(TurretNode::at_rest(elevation, quarter)),
    });
    let turn = world.register_system(turned);
    let at = |world: &mut World, angle: i64, pitch: i64| {
        let aim = TurretAim::of(Num::int(angle), Num::int(pitch));
        world.run_system_with(turn, aim).unwrap();
        [turret, elevation].map(|node| world.get::<Transform>(node).unwrap().rotation)
    };
    let [turned, raised] = at(&mut world, 90, 30);
    assert!((turned * Vec3::X).abs_diff_eq(tilt * Vec3::NEG_Z, 1e-6));
    let (sin, cos) = 30_f32.to_radians().sin_cos();
    assert!((raised * Vec3::X).abs_diff_eq(Vec3::new(0.0, sin, -cos), 1e-6));
    // At rest, each node keeps its rest, as no clip wrote it.
    assert_eq!(at(&mut world, 0, 0), [tilt, quarter]);
    // A clip that poses the turret's node 20° about up turns it from that pose: 20° and 90°.
    world.increment_change_tick();
    let posed = Quat::from_rotation_y(20_f32.to_radians());
    world.get_mut::<Transform>(turret).unwrap().rotation = posed;
    let [turned, _] = at(&mut world, 90, 0);
    let both = posed * quarter;
    assert!((turned * Vec3::X).abs_diff_eq(both * Vec3::X, 1e-6));
    // A frame its clip does not write keeps the pose, turned once, not again.
    assert_eq!(at(&mut world, 90, 0)[0], turned);
    // A clip that moves the node and leaves its rotation, as a recoil's, keeps the base: the
    // node stays turned once, frame after frame, not turned again by each.
    for _ in 0..3 {
        world.increment_change_tick();
        world.get_mut::<Transform>(turret).unwrap().translation.z -= 0.5;
        assert_eq!(at(&mut world, 90, 0)[0], turned);
    }
}

/// Turns each model's tires by `pose`, as the drawings' turn does each frame.
fn rolled(
    In(pose): In<WheelPose>,
    mut models: Query<'_, '_, &mut TireNodes>,
    mut nodes: Query<'_, '_, &mut Transform>,
) {
    for mut tires in &mut models {
        tires.turn(&pose, &mut nodes);
    }
}

#[test]
fn a_tires_node_moves_up_steers_and_spins_in_its_own_frame_from_its_rest_or_its_clips_pose() {
    // A front left tire at rest at (1, 0, 2), tilted 10° about x, and a rear right one at rest
    // at the origin, of a spin of 0.25 rad a metre and a slide of 0.5 a step. Rolled 2 m and slid
    // once, steered 0.25 rad, the front left 0.5 m down and the rear right 0.25 m up: the front
    // moves down its own up, turns 0.25 about it, then spins 2 × 0.25 = 0.5 about its axle, its
    // top forward; the rear moves up and spins 0.5 + 0.5 = 1, not steered.
    let tilt = Quat::from_rotation_x(10_f32.to_radians());
    let front_rest = Transform::from_xyz(1.0, 0.0, 2.0).with_rotation(tilt);
    let mut world = World::new();
    let front = world.spawn(front_rest).id();
    let rear = world.spawn(Transform::IDENTITY).id();
    let tire = |node, axle, side, rest| TireNode {
        node,
        axle,
        side,
        base: rest,
        written: rest,
    };
    world.spawn(TireNodes {
        tires: [
            tire(front, Axle::Front, WheelSide::Left, front_rest),
            tire(rear, Axle::Rear, WheelSide::Right, Transform::IDENTITY),
        ]
        .into(),
        spin: 0.25,
        slide: 0.5,
    });
    let roll = world.register_system(rolled);
    let pose = WheelPose {
        steer: 0.25,
        heights: [-0.5, 0.0, 0.0, 0.25],
        rolled: 2.0,
        slid: 1.0,
    };
    let at = |world: &mut World| {
        world.run_system_with(roll, pose).unwrap();
        [front, rear].map(|node| *world.get::<Transform>(node).unwrap())
    };
    let [turned, spun] = at(&mut world);
    let close = |found: Vec3, expected: Vec3| assert!(found.abs_diff_eq(expected, 1e-6), "{found}");
    close(
        turned.translation,
        Vec3::new(1.0, 0.0, 2.0) + tilt * Vec3::new(0.0, -0.5, 0.0),
    );
    let steered = tilt * Quat::from_rotation_y(0.25) * Quat::from_rotation_z(-0.5);
    assert!(turned.rotation.abs_diff_eq(steered, 1e-6));
    close(spun.translation, Vec3::new(0.0, 0.25, 0.0));
    assert!(spun.rotation.abs_diff_eq(Quat::from_rotation_z(-1.0), 1e-6));
    // Its top rolls forward, +x, as it spins.
    let top = Quat::from_rotation_z(-0.5) * Vec3::Y;
    close(top, Vec3::new(0.5_f32.sin(), 0.5_f32.cos(), 0.0));
    // Turned again, each stays, as no clip wrote it.
    assert_eq!(at(&mut world), [turned, spun]);
    // A clip that poses the front's rotation turns it from that pose, down its posed up; one
    // that moves the rear moves it from that place, its rotation kept.
    let posed = Quat::from_rotation_y(0.5);
    world.get_mut::<Transform>(front).unwrap().rotation = posed;
    world.get_mut::<Transform>(rear).unwrap().translation = Vec3::X;
    let [turned, spun] = at(&mut world);
    let steered = posed * Quat::from_rotation_y(0.25) * Quat::from_rotation_z(-0.5);
    assert!(turned.rotation.abs_diff_eq(steered, 1e-6));
    close(turned.translation, Vec3::new(1.0, -0.5, 2.0));
    close(spun.translation, Vec3::new(1.0, 0.25, 0.0));
    assert!(spun.rotation.abs_diff_eq(Quat::from_rotation_z(-1.0), 1e-6));
}

#[test]
fn an_animations_extension_gives_its_clip_the_timing_of_its_frames_and_hidden_pivots() {
    // A root and an arm on it, its one track the arm's of one key, and the extension: 4 frames
    // at 30 a second, the arm hidden at frames 1 and 2.
    let text = r#"{"asset":{"version":"2.0"},"extensionsUsed":["CAMPFIRE_animation_extras"],
"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"name":"root","children":[1]},{"name":"arm"}],
"animations":[{"channels":[{"sampler":0,"target":{"node":1,"path":"translation"}}],
"samplers":[{"input":0,"output":1}],
"extensions":{"CAMPFIRE_animation_extras":{"frames":4,"rate":30,"hidden":[{"node":1,"runs":[[1,3]]}]}}}],
"accessors":[{"bufferView":0,"componentType":5126,"count":1,"type":"SCALAR","min":[0.0],"max":[0.0]},
{"bufferView":1,"componentType":5126,"count":1,"type":"VEC3"}],
"bufferViews":[{"buffer":0,"byteLength":4},{"buffer":0,"byteOffset":4,"byteLength":12}],
"buffers":[{"byteLength":16,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAAAAAA=="}]}"#;
    // The timing is asked for as the client asks for it, before its file loads, which holds it.
    let mut app = gltf_app(text);
    let server = app.world().resource::<AssetServer>().clone();
    let timing: Handle<ClipTiming> = server.load("model.gltf#Animation0/timing");
    wait(&mut app, &timing);
    let timing = app.world().resource::<Assets<ClipTiming>>().get(&timing);
    assert_eq!(
        timing,
        Some(&ClipTiming {
            frames: 4,
            rate: 30,
            hidden: vec![HiddenPivot {
                pivot: "arm".to_owned(),
                runs: vec![[1, 3]],
            }],
        })
    );
    // Its 4 frames last 2/15 s. A stride of 2 m at 15 m a second takes as long, so its rate
    // stays; a stride of 1 m takes half, so it plays twice as fast; at 7.5 m a second, as long.
    let timing = timing.unwrap();
    assert_eq!(
        [
            timing.walked(2.0, 15.0),
            timing.walked(1.0, 15.0),
            timing.walked(1.0, 7.5)
        ],
        [1.0, 2.0, 1.0]
    );
}

#[test]
fn a_model_at_a_bone_stands_where_its_hosts_node_stands_at_its_own_scale() {
    // A host of scale 2 whose `turret`, a meter up and turned 90° about up, holds `firepoint01`
    // a meter along its +x: the node stands at 2 × (0, 1, −1), as the turn takes +x to −z, turned
    // 90°, and a model of scale 0.5 at it stands there of its own scale, 0.5, as the host's scale
    // moves its nodes alone (02-engine-core.md, A model may be drawn at another's bone). The
    // tolerance is the `f32` rounding of the quarter turn's sine and cosine.
    let mut world = World::new();
    let quarter = Quat::from_rotation_y(FRAC_PI_2);
    let host = world.spawn(Transform::from_scale(Vec3::splat(2.0))).id();
    let mut scenes = LookScenes::default();
    let scene = scenes.naming("tank.glb#Scene0", &["hull", "firepoint01"]);
    let bone = scenes.place(scene, "firepoint01").unwrap();
    world.insert_resource(scenes);
    let turret = Transform::from_xyz(0.0, 1.0, 0.0).with_rotation(quarter);
    let turret = world
        .spawn((turret, Name::new("turret"), ChildOf(host)))
        .id();
    let point = Transform::from_xyz(1.0, 0.0, 0.0);
    let point = world
        .spawn((point, Name::new("firepoint01"), ChildOf(turret)))
        .id();
    // The host's dressing found the node of the bone's place; one of no such node found none.
    let dressed = Dressed::naming(2, &mut [(bone, point)]);
    let undressed = Dressed::naming(2, &mut []);
    let attached = AtBone::new(host, bone, 0.5);
    let model = world.spawn((attached, Transform::IDENTITY)).id();
    let follow = world.register_system(UnitModelsPlugin::follow_bones);
    // Before its host is dressed, the model waits where it stands.
    world.run_system(follow).unwrap();
    assert_eq!(*world.get::<Transform>(model).unwrap(), Transform::IDENTITY);
    world.entity_mut(host).insert(dressed);
    world.run_system(follow).unwrap();
    let stands = *world.get::<Transform>(model).unwrap();
    assert!(
        stands
            .translation
            .abs_diff_eq(Vec3::new(0.0, 2.0, -2.0), 1e-6)
    );
    assert!(stands.rotation.abs_diff_eq(quarter, 1e-6));
    assert_eq!(stands.scale, Vec3::splat(0.5));
    // A host of no such node leaves the model as it stands, the node missing for good.
    let bare = world.spawn((Transform::IDENTITY, undressed)).id();
    let lost = AtBone::new(bare, bone, 0.5);
    let lost = world.spawn((lost, Transform::from_xyz(5.0, 0.0, 0.0))).id();
    world.run_system(follow).unwrap();
    assert_eq!(
        *world.get::<Transform>(lost).unwrap(),
        Transform::from_xyz(5.0, 0.0, 0.0)
    );
    assert_eq!(world.get::<AtBone>(lost).unwrap().node, BoneNode::Missing);
    world.spawn((Name::new("firepoint01"), ChildOf(bare)));
    world.run_system(follow).unwrap();
    assert_eq!(world.get::<AtBone>(lost).unwrap().node, BoneNode::Missing);
    // The model that follows keeps the node it found, looked up once.
    assert_eq!(
        world.get::<AtBone>(model).unwrap().node,
        BoneNode::At(point)
    );
    assert!(world.get::<AtBone>(model).unwrap().follows(host));
    assert!(!world.get::<AtBone>(model).unwrap().follows(bare));
}
