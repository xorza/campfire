use std::hint::black_box;
use std::num::NonZeroU32;
use std::time::Duration;

use bevy::animation::graph::AnimationGraph;
use bevy::animation::{AnimationClip, AnimationPlayer};
use bevy::app::App;
use bevy::asset::{AssetApp, AssetPath, AssetPlugin, AssetServer, Assets};
use bevy::ecs::change_detection::{DetectChangesMut, Mut};
use bevy::ecs::entity::Entity;
use bevy::ecs::world::World;
use bevy::math::Vec3;
use bevy::time::{Fixed, Time};
use bevy::world_serialization::WorldAsset;
use campfire_app_threads::OneThreadPlugins;
use campfire_client_files::ClientUnits;
use campfire_codec::Toml;
use campfire_common::Tick;
use campfire_host::ShownTick;
use campfire_measure::{Kind, Scale};
use campfire_names::MatchNames;
use campfire_sim::{MatchRate, Position, SimTick};
use campfire_units::{TypeOrigin, TypeOriginBook};
use campfire_values::{PackageIndex, Team, UnitTags, UnitType};
use criterion::Criterion;

use crate::view::client_data::ClientLoad;
use crate::view::drawing::DrawingOf;
use crate::view::glide::{Glide, Spot};
use crate::view::look_clips::{ClipTiming, LookClips};
use crate::view::look_states::{LookStates, LookStatesPlugin};
use crate::view::model_scenes::ModelScenes;
use crate::view::producer_doors::ProducerDoors;
use crate::view::unit_looks::look_scenes::LookScenes;
use crate::view::unit_looks::{LookTypes, UnitLooks};
use crate::view::unit_models::ModelPivots;
use crate::view::unit_models::dressed::Dressed;
use crate::view::view_clock::ViewClock;
use crate::view::weapon_clips::WeaponClips;

/// The drawings of a battle: half walk, each on a clip that loops, and half stand, each on a clip
/// that played once.
const DRAWINGS: usize = 300;

/// A walker, whose one state loops a clip, and a gun, whose one state plays a clip once.
const LOOKS: &str = r#"
    [units.walker]
    draws = [{ states = [{ sets = [[]], models = [{ model = "walker.glb" }], animation = { clips = [{ animation = "walk.glb" }], mode = "loop" } }] }]

    [units.gun]
    draws = [{ states = [{ sets = [[]], models = [{ model = "gun.glb" }], animation = { clips = [{ animation = "fire.glb" }], mode = "once" } }] }]
"#;

/// A frame of 16 ms.
const FRAME: Duration = Duration::from_millis(16);

/// One frame's pick and play of `DRAWINGS` drawings of one dressed model each, of a player and no
/// pivot: half moved since the last frame, which the pick visits and whose looping clips the play
/// moves and seeks, and half at rest on a clip that completed, which the play passes by.
pub(crate) fn pick_play(c: &mut Criterion) {
    let mut group = Kind::Atomic.group(c, "look_states", Scale::Sample);
    group.throughput(campfire_measure::elements(DRAWINGS));
    let mut app = App::new();
    app.add_plugins((OneThreadPlugins, AssetPlugin::default()));
    app.init_asset::<WorldAsset>();
    app.init_asset::<AnimationClip>();
    app.init_asset::<AnimationGraph>();
    app.init_asset::<ClipTiming>();
    let units = Toml::parse::<ClientUnits>(LOOKS).expect("the bench's looks");
    let data = ClientLoad::of_looks([units]);
    let origins: TypeOriginBook = ["walker", "gun"]
        .into_iter()
        .map(|name| TypeOrigin {
            package: PackageIndex::MODE,
            name: name.into(),
        })
        .collect();
    let names = MatchNames::default();
    let types = LookTypes {
        origins: &origins,
        variations: None,
        names: &names,
    };
    let mut scenes = LookScenes::default();
    let looks = UnitLooks::of(types, &data, &mut scenes);
    let world = app.world_mut();
    world.insert_resource(scenes);
    world.init_resource::<ModelScenes>();
    world.init_resource::<LookClips>();
    world.init_resource::<WeaponClips>();
    world.init_resource::<ProducerDoors>();
    world.init_resource::<Time<ViewClock>>();
    world.init_resource::<Time<Fixed>>();
    world.insert_resource(SimTick::new(Tick::new(0)));
    world.init_resource::<ShownTick>();
    // Each clip of 4 frames, at 30 a second, its animation loaded.
    for file in ["walk.glb", "fire.glb"] {
        let path = AssetPath::from(format!("package://0/{file}"));
        let assets = world.resource::<AssetServer>().clone();
        let clip = world.resource_scope(|world, mut clips: Mut<'_, LookClips>| {
            let mut graphs = world.resource_mut::<Assets<AnimationGraph>>();
            clips.clip(&path, &assets, &mut graphs)
        });
        let timing = ClipTiming {
            frames: 4,
            rate: 30,
            hidden: Vec::new(),
        };
        let mut timings = world.resource_mut::<Assets<ClipTiming>>();
        timings
            .insert(clip.timing.id(), timing)
            .expect("the clip's timing");
        let mut animations = world.resource_mut::<Assets<AnimationClip>>();
        animations
            .insert(clip.animation, AnimationClip::default())
            .expect("the clip's animation");
    }
    let spot = Spot {
        point: Vec3::ZERO,
        yaw: 0.0,
    };
    let types: Vec<UnitType> = origins.iter().map(|(unit_type, _)| unit_type).collect();
    let drawn: Vec<[Entity; 2]> = types
        .iter()
        .cycle()
        .take(DRAWINGS)
        .zip(0..)
        .map(|(&unit_type, seed)| {
            let draws = looks.draws(unit_type, None).expect("the type's draws");
            let states = LookStates::new(unit_type, None, draws, seed);
            let parts = (
                unit_type,
                UnitTags::default(),
                Team::new(0),
                Position::from((0, 0, 0)),
            );
            let unit = world.spawn(parts).id();
            let root = world.spawn((DrawingOf(unit), Glide::ticked(spot), states));
            [unit, root.id()]
        })
        .collect();
    world.insert_resource(looks);
    world.insert_resource(MatchRate::new(NonZeroU32::new(30).unwrap()));
    let pick = world.register_system(LookStatesPlugin::pick);
    let play = world.register_system(LookStatesPlugin::play);
    let frame = |world: &mut World| {
        world.resource_mut::<Time<ViewClock>>().advance_by(FRAME);
        for &[unit, _] in drawn.iter().step_by(2) {
            let mut position = world.get_mut::<Position>(unit).expect("a walker");
            position.set_changed();
        }
        world.run_system(pick).expect("the pick runs");
        world.run_system(play).expect("the play runs");
    };
    // The first frame spawns each drawing's model, which is then dressed, as its scene spawned
    // would dress it; a second of frames then plays each once clip to its end, and holds it.
    frame(world);
    for &[_, root] in &drawn {
        let states = world.get::<LookStates>(root).expect("a drawing's states");
        let model = states.draws[0].models()[0];
        let player = world.spawn(AnimationPlayer::default()).id();
        let pivots = ModelPivots {
            player,
            meshes: Vec::new(),
        };
        world
            .entity_mut(model)
            .insert(Dressed::hiding(Vec::new(), Some(pivots)));
    }
    for _ in 0..60 {
        frame(world);
    }
    let held = |world: &World| {
        let moving = |&&[_, root]: &&[Entity; 2]| {
            let states = world.get::<LookStates>(root).expect("a drawing's states");
            states.draws[0].moves()
        };
        DRAWINGS - drawn.iter().filter(moving).count()
    };
    assert_eq!(held(world), DRAWINGS / 2, "each once clip is held");
    group.bench_function("pick_play", |b| {
        b.iter(|| {
            frame(world);
            black_box(&*world);
        });
    });
}
