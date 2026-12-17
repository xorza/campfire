use std::hint::black_box;

use bevy::camera::visibility::Visibility;
use bevy::ecs::entity::Entity;
use bevy::ecs::world::World;
use campfire_measure::{Kind, Scale};
use criterion::Criterion;

use crate::view::node_mask::NodeMask;
use crate::view::unit_looks::look_model::{LookNodes, TurretAt};
use crate::view::unit_looks::look_scenes::LookScenes;
use crate::view::unit_models::UnitModelsPlugin;
use crate::view::unit_models::dressed::{Dressed, NamedNodes};

/// The dressed models of a battle, and the names each one's look names.
const MODELS: usize = 300;
const NAMES: usize = 40;

/// One frame's redress of `MODELS` kept models of one scene of `NAMES` names, a node each, each
/// given a new mask of 4 changed names, as a state change of each firing unit gives its model:
/// the 2 names it hid shown, and 2 others hidden.
pub(crate) fn redress(c: &mut Criterion) {
    let mut group = Kind::Atomic.group(c, "unit_models", Scale::Sample);
    group.throughput(campfire_measure::elements(MODELS));
    let names: Vec<String> = (0..NAMES).map(|at| format!("node{at}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut scenes = LookScenes::default();
    let scene = scenes.naming("tank.glb#Scene0", &names);
    let masks = [[0, 1], [2, 3]].map(NodeMask::of);
    let nodes = |hide| LookNodes {
        scene,
        hide,
        turret: TurretAt::default(),
        tires: None,
    };
    let mut world = World::new();
    let models: Vec<Entity> = (0..MODELS)
        .map(|_| {
            let mut placed: Vec<_> = (names.iter())
                .map(|name| {
                    let at = scenes.place(scene, name).expect("a name of the scene");
                    (at, world.spawn(Visibility::Inherited).id())
                })
                .collect();
            let dressed = Dressed {
                hidden: Vec::new(),
                pivots: None,
                nodes: NamedNodes::of(NAMES, &mut placed),
                hides: NodeMask::default(),
            };
            world.spawn((nodes(NodeMask::default()), dressed)).id()
        })
        .collect();
    let system = world.register_system(UnitModelsPlugin::redress);
    let mut frame = 0;
    group.bench_function("redress", |b| {
        b.iter(|| {
            let look_nodes = nodes(masks[frame % 2]);
            frame += 1;
            for &model in &models {
                *world.get_mut::<LookNodes>(model).expect("a model") = look_nodes;
            }
            world.run_system(system).expect("the redress runs");
            black_box(&world);
        });
    });
}
