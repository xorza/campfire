use std::num::NonZeroU32;

use bevy::animation::animation_curves::{AnimatableCurve, AnimatableKeyframeCurve};
use bevy::animation::graph::AnimationNodeIndex;
use bevy::animation::{AnimatedBy, AnimationPlugin, AnimationTargetId, animated_field};
use bevy::asset::{AssetId, AssetPath, Handle};
use bevy::ecs::bundle::Bundle;
use bevy::ecs::change_detection::Mut;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::name::Name;
use bevy::ecs::system::SystemState;
use bevy::ecs::world::World;
use bevy::math::Vec3;
use bevy::time::TimeUpdateStrategy;
use bevy::world_serialization::{WorldAsset, WorldAssetRoot};
use campfire_client_files::ClientUnits;
use campfire_codec::Toml;
use campfire_names::MatchNames;
use campfire_production::SiteStart;
use campfire_sim::IdAllocator;
use campfire_units::{BodyUnit, Meter, TypeOrigin, TypeOriginBook};
use campfire_values::{PackageIndex, Rank, Team};

use super::*;
use crate::test_app;
use crate::view::ViewPlugin;
use crate::view::client_data::ClientLoad;
use crate::view::look_clips::{HiddenPivot, LookClip};
use crate::view::unit_looks::look_model::LookNodes;
use crate::view::unit_looks::{LookTypes, Showing};
use crate::view::unit_models::{ModelPivots, PivotMeshes};

/// A tank whose state changes by its life: whole, of its flag hidden; damaged, of the same model
/// and no node hidden; really damaged, a wreck; and scratched, of no model.
const TANK: &str = r#"
    [units.tank]
    draws = [{ states = [
        { sets = [[]], models = [{ model = "tank.glb", hide = ["flag"] }] },
        { sets = [["damaged"]], models = [{ model = "tank.glb" }] },
        { sets = [["really"]], models = [{ model = "wreck.glb" }] },
        { sets = [["scratched"]], models = [] },
    ] }]

    [conditions]
    damaged = { test = "life", above = "0.25", at_most = "0.5" }
    really = { test = "life", above = "0", at_most = "0.25" }
    scratched = { test = "life", above = "0.75", at_most = "0.875" }
"#;

/// The models under `root`: each one's scene's file, and whether it waits to replace another.
fn models(world: &World, root: Entity) -> Vec<(String, bool)> {
    let children = world.get::<Children>(root).into_iter().flatten();
    children
        .map(|&model| {
            let scene = &world.get::<WorldAssetRoot>(model).unwrap().0;
            let path = scene.path().unwrap().to_string();
            let file = path
                .trim_start_matches("package://0/")
                .trim_end_matches("#Scene0");
            (file.to_owned(), world.get::<Replaces>(model).is_some())
        })
        .collect()
}

/// A view app that draws the looks of `units`, a units file, of the mode's one type `name`, and
/// that type.
fn looks_app(units: &str, name: &str) -> (App, UnitType) {
    let mut app = test_app::view();
    app.add_plugins((ViewPlugin, LookStatesPlugin));
    app.init_asset::<WorldAsset>();
    app.add_plugins(AnimationPlugin);
    let data = ClientLoad::of_looks([Toml::parse::<ClientUnits>(units).unwrap()]);
    let origins: TypeOriginBook = [TypeOrigin {
        package: PackageIndex::MODE,
        name: name.into(),
    }]
    .into_iter()
    .collect();
    let unit_type = origins.iter().next().unwrap().0;
    let names = MatchNames::default();
    let types = LookTypes {
        origins: &origins,
        variations: None,
        names: &names,
    };
    let mut scenes = LookScenes::default();
    app.insert_resource(UnitLooks::of(types, &data, &mut scenes));
    app.insert_resource(MatchRate::new(NonZeroU32::new(30).unwrap()));
    app.insert_resource(scenes);
    app.insert_resource(data);
    step(&mut app, 0);
    (app, unit_type)
}

/// Gives the clip of each file of `clips` its frames, at 30 a second, as its file loaded would.
fn timings(app: &mut App, clips: &[(&str, u32)]) {
    for &(file, frames) in clips {
        let path = AssetPath::from(format!("package://0/{file}"));
        let clip = app
            .world_mut()
            .resource_scope(|world, mut clips: Mut<'_, LookClips>| {
                world.resource_scope(|world, mut graphs: Mut<'_, Assets<AnimationGraph>>| {
                    clips.clip(&path, world.resource::<AssetServer>(), &mut graphs)
                })
            });
        let timing = ClipTiming {
            frames,
            rate: 30,
            hidden: Vec::new(),
        };
        let mut timings = app.world_mut().resource_mut::<Assets<ClipTiming>>();
        timings.insert(clip.timing.id(), timing).unwrap();
    }
}

/// Gives the clip of the file `file` its animation, as its file loaded would: `target` moved
/// along x from 0 to `x` over `seconds`. The clip.
fn animation(
    app: &mut App,
    file: &str,
    target: AnimationTargetId,
    [x, seconds]: [f32; 2],
) -> LookClip {
    let path = AssetPath::from(format!("package://0/{file}"));
    let world = app.world_mut();
    let clip = world.resource_scope(|world, mut clips: Mut<'_, LookClips>| {
        world.resource_scope(|world, mut graphs: Mut<'_, Assets<AnimationGraph>>| {
            clips.clip(&path, world.resource::<AssetServer>(), &mut graphs)
        })
    });
    let keys = [(0.0, Vec3::ZERO), (seconds, Vec3::X * x)];
    let curve = AnimatableKeyframeCurve::new(keys).unwrap();
    let mut animation = AnimationClip::default();
    let moved = AnimatableCurve::new(animated_field!(Transform::translation), curve);
    animation.add_curve_to_target(target, moved);
    let mut animations = world.resource_mut::<Assets<AnimationClip>>();
    animations.insert(clip.animation, animation).unwrap();
    clip
}

/// Runs a frame `ms` milliseconds long.
fn step(app: &mut App, ms: u64) {
    let frame = Duration::from_millis(ms);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(frame));
    app.update();
}

/// Spawns a unit of `parts`, and runs a frame, which draws it: the unit, and its drawing's root.
fn drawn(app: &mut App, parts: impl Bundle) -> [Entity; 2] {
    let id = IdAllocator::default().allocate();
    let at = Position::from((0, 0, 0));
    let unit = app
        .world_mut()
        .spawn((id, BodyUnit, at, Team::new(0), parts))
        .id();
    step(app, 0);
    [unit, app.world().get::<Drawing>(unit).unwrap().root()]
}

#[test]
fn a_units_draw_takes_the_state_of_its_life_keeping_a_model_of_the_same_scene() {
    let (mut app, tank_type) = looks_app(TANK, "tank");
    let life = Life::new(Meter::new(Num::int(8)).unwrap());
    let [unit, root] = drawn(&mut app, (tank_type, life));
    // Whole, its first state's model is shown at once, its flag hidden; its scene alone is
    // loaded.
    assert_eq!(models(app.world(), root), [("tank.glb".to_owned(), false)]);
    let loaded = |app: &App| app.world().resource::<ModelScenes>().count();
    assert_eq!(loaded(&app), 1);
    let first = app.world().get::<Children>(root).unwrap()[0];
    let hidden = |app: &App, model| {
        let nodes = *app.world().get::<LookNodes>(model).unwrap();
        let hidden = nodes.hidden(app.world().resource::<LookScenes>());
        hidden.into_iter().map(str::to_owned).collect::<Vec<_>>()
    };
    assert_eq!(hidden(&app, first), ["flag"]);
    // At half its life, damaged: the same model, which hides its nodes again, hiding none.
    let hurt = |app: &mut App, by: i64| {
        let mut life = app.world_mut().get_mut::<Life>(unit).unwrap();
        life.take(Num::int(by));
        step(app, 0);
    };
    hurt(&mut app, 4);
    assert_eq!(models(app.world(), root), [("tank.glb".to_owned(), false)]);
    assert_eq!(app.world().get::<Children>(root).unwrap()[0], first);
    assert!(hidden(&app, first).is_empty());
    // At 1 of 8, really damaged: the wreck's scene loads, and the wreck spawns hidden to replace
    // the tank, which stays drawn until the wreck is dressed.
    hurt(&mut app, 3);
    assert_eq!(loaded(&app), 2);
    assert_eq!(
        models(app.world(), root),
        [
            ("tank.glb".to_owned(), false),
            ("wreck.glb".to_owned(), true)
        ]
    );
    let wreck = app.world().get::<Children>(root).unwrap()[1];
    assert_eq!(
        app.world().get::<Visibility>(wreck),
        Some(&Visibility::Hidden)
    );
    assert_eq!(app.world().get::<Replaces>(wreck), Some(&Replaces(first)));
    // Healed before the wreck shows: the wreck goes, and a new tank replaces the first, still
    // drawn.
    app.world_mut()
        .get_mut::<Life>(unit)
        .unwrap()
        .add(Num::int(7));
    step(&mut app, 0);
    assert_eq!(
        models(app.world(), root),
        [
            ("tank.glb".to_owned(), false),
            ("tank.glb".to_owned(), true)
        ]
    );
    assert!(app.world().get_entity(wreck).is_err());
    let again = app.world().get::<Children>(root).unwrap()[1];
    assert_eq!(app.world().get::<Replaces>(again), Some(&Replaces(first)));
    // Scratched to 7 of 8 before the new tank shows, of no model: the new tank goes, and the
    // first with it.
    hurt(&mut app, 1);
    assert!(models(app.world(), root).is_empty());
    assert!(app.world().get_entity(first).is_err() && app.world().get_entity(again).is_err());
}

/// A tank and a gun at its `turret`: at rest; damaged, the same two, the tank's flag hidden; and
/// really damaged, a wreck in the tank's place, the gun at its `turret`.
const MOUNTED: &str = r#"
    [units.tank]
    draws = [{ states = [
        { sets = [[]], models = [{ model = "tank.glb" }, { model = "gun.glb", bone = "turret" }] },
        { sets = [["damaged"]], models = [{ model = "tank.glb", hide = ["flag"] }, { model = "gun.glb", bone = "turret" }] },
        { sets = [["really"]], models = [{ model = "wreck.glb" }, { model = "gun.glb", bone = "turret" }] },
    ] }]

    [conditions]
    damaged = { test = "life", above = "0.25", at_most = "0.5" }
    really = { test = "life", above = "0", at_most = "0.25" }
"#;

#[test]
fn a_kept_model_at_a_bone_keeps_the_node_it_found_while_its_host_is_kept() {
    let (mut app, tank_type) = looks_app(MOUNTED, "tank");
    let life = Life::new(Meter::new(Num::int(8)).unwrap());
    let [unit, root] = drawn(&mut app, (tank_type, life));
    let children = |app: &App| app.world().get::<Children>(root).unwrap().to_vec();
    let [tank, gun] = children(&app)[..] else {
        panic!("a tank and its gun");
    };
    // The gun follows the tank, and found its node of the tank's scene, as its dressing would
    // give it.
    let at_bone = |app: &App, model| *app.world().get::<AtBone>(model).unwrap();
    assert!(at_bone(&app, gun).follows(tank));
    let found = at_bone(&app, gun).found(tank);
    app.world_mut().entity_mut(gun).insert(found);
    let hurt = |app: &mut App, by: i64| {
        let mut life = app.world_mut().get_mut::<Life>(unit).unwrap();
        life.take(Num::int(by));
        step(app, 0);
    };
    // Damaged: both models are kept, and the gun keeps the node it found, searched once. A model
    // that stands at its host's bone is placed by that alone: the play, which draws each other
    // model at its place, leaves the gun where its bone stood it, 2 m up.
    let height = |app: &App, model| app.world().get::<Transform>(model).unwrap().translation.y;
    for model in [tank, gun] {
        let mut transform = app.world_mut().get_mut::<Transform>(model).unwrap();
        transform.translation.y = 2.0;
    }
    hurt(&mut app, 4);
    assert_eq!(children(&app), [tank, gun]);
    assert_eq!(at_bone(&app, gun), found);
    assert_eq!([tank, gun].map(|model| height(&app, model)), [0.0, 2.0]);
    // Really damaged: a wreck spawns to take the tank's place, and the model at its bone, the
    // gun kept or a new one, follows the wreck and waits for its dressing.
    hurt(&mut app, 3);
    let now = children(&app);
    let of = |holds: &dyn Fn(Entity) -> bool| now.iter().copied().find(|&model| holds(model));
    let wreck = of(&|model| app.world().get::<Replaces>(model).is_some()).unwrap();
    let mounted = of(&|model| app.world().get::<AtBone>(model).is_some()).unwrap();
    assert_eq!(*app.world().get::<Replaces>(wreck).unwrap(), Replaces(tank));
    assert!(at_bone(&app, mounted).follows(wreck));
    assert_ne!(at_bone(&app, mounted), found);
}

/// A tank of keyed states: at rest, a loop; damaged, its clip once, which a turn between the two
/// precedes; really damaged, a wreck that lets the damaged state finish its clip first, and a gun
/// at its bone. Its first slot fires from the tank's muzzle, and then from the gun's.
const KEYED: &str = r#"
    [units.tank]
    draws = [{ states = [
        { sets = [[]], models = [{ model = "tank.glb" }], key = "rest", animation = { clips = [{ animation = "rest.glb" }], mode = "loop" }, fire_bones = [{ slot = 0, model = 0, barrels = [{ bone = "muzzle" }] }] },
        { sets = [["damaged"]], models = [{ model = "tank.glb" }], key = "hurt", animation = { clips = [{ animation = "hurt.glb" }], mode = "once" }, fire_bones = [{ slot = 0, model = 0, barrels = [{ bone = "muzzle" }] }] },
        { sets = [["really"]], models = [{ model = "wreck.glb" }, { model = "gun.glb", bone = "turret" }], waits_for = "hurt", fire_bones = [{ slot = 0, model = 1, barrels = [{ bone = "muzzle" }] }] },
    ], transitions = [
        { from = "rest", to = "hurt", models = [{ model = "turn.glb" }], animation = { clips = [{ animation = "turn.glb" }], mode = "once" } },
    ] }]

    [conditions]
    damaged = { test = "life", above = "0.25", at_most = "0.5" }
    really = { test = "life", above = "0", at_most = "0.25" }
"#;

#[test]
fn a_draw_shows_the_transition_between_two_keys_and_lets_a_state_finish_its_clip() {
    let (mut app, tank_type) = looks_app(KEYED, "tank");
    // The rest's clip of 11 frames, the turn's of 3, the damaged one's of 4.
    timings(
        &mut app,
        &[("rest.glb", 11), ("turn.glb", 3), ("hurt.glb", 4)],
    );
    let life = Life::new(Meter::new(Num::int(8)).unwrap());
    let [unit, root] = drawn(&mut app, (tank_type, life));
    let show = |app: &App| app.world().get::<LookStates>(root).unwrap().draws[0].clone();
    let at = |app: &App| (show(app).showing(), show(app).pending());
    assert_eq!(at(&app), (Some(Showing::State(0)), None));
    // The first slot's barrels are of the model at their place among the shown state's models,
    // none during a transition, whose models are its own (02-engine-core.md, A carried
    // model's barrels are its carrier's).
    let fires_under = |app: &App| {
        let states = app.world().get::<LookStates>(root).unwrap();
        let barrels = states
            .barrels(app.world().resource::<UnitLooks>(), 0)
            .unwrap();
        // Its bone is the place of `muzzle` among the names of its model's scene.
        let bone = barrels.barrels[0].bone.unwrap();
        if let Some(model) = barrels.model {
            let scene = app.world().get::<LookNodes>(model).unwrap().scene;
            let names = app.world().resource::<LookScenes>().names(scene);
            assert_eq!(&*names[bone.index()], "muzzle");
        }
        barrels.model
    };
    let child = |app: &App, at: usize| app.world().get::<Children>(root).unwrap()[at];
    assert_eq!(fires_under(&app), Some(child(&app, 0)));
    // Damaged: the turn from rest to hurt shows first, its model to replace the tank's, the
    // damaged state next; the turn's clip stands at its first frame.
    let hurt = |app: &mut App, by: i64| {
        let mut life = app.world_mut().get_mut::<Life>(unit).unwrap();
        life.take(Num::int(by));
    };
    hurt(&mut app, 4);
    step(&mut app, 0);
    assert_eq!(at(&app), (Some(Showing::Transition(0)), Some(1)));
    assert_eq!(show(&app).playing(), Some((0, Some(0.0))));
    assert_eq!(fires_under(&app), None);
    assert_eq!(
        models(app.world(), root),
        [
            ("tank.glb".to_owned(), false),
            ("turn.glb".to_owned(), true)
        ]
    );
    // A tenth of a second plays the turn's 3 frames to its last, 2, which this frame draws; the
    // next frame finds it complete, and shows the damaged state, its clip at its first frame.
    step(&mut app, 100);
    assert_eq!(at(&app), (Some(Showing::Transition(0)), Some(1)));
    assert_eq!(show(&app).playing(), Some((0, Some(2.0))));
    step(&mut app, 0);
    assert_eq!(at(&app), (Some(Showing::State(1)), None));
    assert_eq!(show(&app).playing(), Some((0, Some(0.0))));
    // Really damaged as its clip plays its first frame: the wreck waits for the damaged clip,
    // 0.3 of a frame on after 10 ms.
    hurt(&mut app, 3);
    step(&mut app, 10);
    assert_eq!(at(&app), (Some(Showing::State(1)), Some(2)));
    // A tenth of a second plays it to its last frame, 3; the next frame, the wreck shows, of no
    // clip.
    step(&mut app, 100);
    assert_eq!(show(&app).playing(), Some((0, Some(3.0))));
    step(&mut app, 0);
    assert_eq!(at(&app), (Some(Showing::State(2)), None));
    let shown = models(app.world(), root);
    assert_eq!(
        shown[shown.len() - 2..],
        [
            ("wreck.glb".to_owned(), true),
            ("gun.glb".to_owned(), false)
        ]
    );
    assert_eq!(fires_under(&app), Some(show(&app).models()[1]));
    assert_eq!(show(&app).models()[1], child(&app, shown.len() - 1));
}

/// A tank of one model: at rest, a clip played once; damaged, another, once too.
const RESTING: &str = r#"
    [units.tank]
    draws = [{ states = [
        { sets = [[]], models = [{ model = "tank.glb" }], animation = { clips = [{ animation = "rest.glb" }], mode = "once" } },
        { sets = [["damaged"]], models = [{ model = "tank.glb" }], animation = { clips = [{ animation = "hurt.glb" }], mode = "once" } },
    ] }]

    [conditions]
    damaged = { test = "life", above = "0.25", at_most = "0.5" }
"#;

#[test]
fn a_clip_at_rest_is_held_its_player_stopped_until_its_draw_shows_anew_or_a_model_is_dressed() {
    let (mut app, tank_type) = looks_app(RESTING, "tank");
    // Each clip of 31 frames at 30 a second, a second long, moves the arm 3 m along x.
    timings(&mut app, &[("rest.glb", 31), ("hurt.glb", 31)]);
    let arm = AnimationTargetId::from_name(&Name::new("arm"));
    let clips = ["rest.glb", "hurt.glb"].map(|file| animation(&mut app, file, arm, [3.0, 1.0]));
    let life = Life::new(Meter::new(Num::int(8)).unwrap());
    let [unit, root] = drawn(&mut app, (tank_type, life));
    // The model dressed, as its scene spawned would dress it: a player, and the arm it moves.
    let model = app.world().get::<Children>(root).unwrap()[0];
    let dress = |app: &mut App| {
        let player = app.world_mut().spawn(AnimationPlayer::default()).id();
        let pivot = (Transform::default(), arm, AnimatedBy(player));
        let pivot = app.world_mut().spawn(pivot).id();
        let pivots = ModelPivots {
            player,
            meshes: Vec::new(),
        };
        let dressed = Dressed::hiding(Vec::new(), Some(pivots));
        app.world_mut().entity_mut(model).insert(dressed);
        [player, pivot]
    };
    let [player, pivot] = dress(&mut app);
    let run = |app: &App| app.world().get::<LookStates>(root).unwrap().draws[0].run();
    let frame = |app: &App| {
        let states = app.world().get::<LookStates>(root).unwrap();
        states.draws[0].playing().unwrap().1
    };
    let played = |app: &App, player| {
        let player = app.world().get::<AnimationPlayer>(player).unwrap();
        let nodes = player.playing_animations().map(|(&node, _)| node);
        nodes.collect::<Vec<_>>()
    };
    let playing = |app: &App| played(app, player);
    let x_of = |app: &App, pivot| app.world().get::<Transform>(pivot).unwrap().translation.x;
    let arm_x = |app: &App| x_of(app, pivot);
    let changed = |app: &App| {
        let of = |entity: Entity| app.world().entity(entity);
        [
            of(pivot).get_change_ticks::<Transform>().unwrap().changed,
            of(root).get_change_ticks::<LookStates>().unwrap().changed,
        ]
    };
    // 7 frames of an eighth of a second play it to 0.875 s, frame 26.25, its player playing its
    // node still at that time, and the arm 2.625 m along.
    for _ in 0..7 {
        step(&mut app, 125);
    }
    assert_eq!((run(&app), frame(&app)), (ClipRun::Moving, Some(26.25)));
    assert_eq!(playing(&app), [clips[0].node]);
    assert_eq!(arm_x(&app), 2.625);
    // The eighth ends it at its last frame, 30, which this frame poses: it settles.
    step(&mut app, 125);
    assert_eq!((run(&app), frame(&app)), (ClipRun::Settling, Some(30.0)));
    assert_eq!((playing(&app), arm_x(&app)), (vec![clips[0].node], 3.0));
    // A tenth of a second on, 1.1 s in, it is held: its player plays nothing, the arm where its
    // last pose stood it; and three frames more write neither the arm nor the drawing's states.
    step(&mut app, 100);
    assert_eq!((run(&app), playing(&app)), (ClipRun::Held, Vec::new()));
    let at_rest = changed(&app);
    for _ in 0..3 {
        step(&mut app, 100);
    }
    assert_eq!((changed(&app), arm_x(&app)), (at_rest, 3.0));
    // Its model dressed anew, of another player and arm, as a scene that spawns late dresses it:
    // the next frame poses that arm at the clip's last frame, and the one after holds it.
    let [late_player, late_pivot] = dress(&mut app);
    step(&mut app, 100);
    assert_eq!((run(&app), frame(&app)), (ClipRun::Settling, Some(30.0)));
    assert_eq!(played(&app, late_player), [clips[0].node]);
    assert_eq!(x_of(&app, late_pivot), 3.0);
    step(&mut app, 100);
    assert_eq!(run(&app), ClipRun::Held);
    assert_eq!(played(&app, late_player), Vec::new());
    let [player, pivot] = [late_player, late_pivot];
    let playing = |app: &App| played(app, player);
    let arm_x = |app: &App| x_of(app, pivot);
    // Damaged, its draw shows its other state: that clip plays from its first frame, in its own
    // graph.
    let mut life = app.world_mut().get_mut::<Life>(unit).unwrap();
    life.take(Num::int(4));
    step(&mut app, 0);
    assert_eq!((run(&app), frame(&app)), (ClipRun::Moving, Some(0.0)));
    step(&mut app, 125);
    assert_eq!((run(&app), frame(&app)), (ClipRun::Moving, Some(3.75)));
    assert_eq!((playing(&app), arm_x(&app)), (vec![clips[1].node], 0.375));
    let graph = app.world().get::<AnimationGraphHandle>(player).unwrap();
    assert_eq!(graph.0, clips[1].graph);
}

/// A clip whose animation has not loaded is not held, as its pose is not applied yet; nor is one
/// that waits for a state to show next, a manual clip is held where it stands, and a state of no
/// clip holds no clip.
#[test]
fn a_clip_rests_only_once_its_pose_is_applied_and_no_frame_moves_it() {
    use ClipRun::{Held, Moving, Settling};
    let looks = r#"
        [units.tank]
        draws = [
            { states = [{ sets = [[]], models = [{ model = "tank.glb" }], animation = { clips = [{ animation = "once.glb" }], mode = "once" } }] },
            { states = [{ sets = [[]], models = [{ model = "gun.glb" }], animation = { clips = [{ animation = "manual.glb" }], mode = "manual", start = "last" } }] },
            { states = [{ sets = [[]], models = [{ model = "flag.glb" }] }] },
            { states = [{ sets = [[]], models = [{ model = "dish.glb" }], animation = { clips = [{ animation = "loop.glb" }], mode = "loop" } }] },
        ]
    "#;
    let (mut app, tank_type) = looks_app(looks, "tank");
    timings(
        &mut app,
        &[("once.glb", 4), ("manual.glb", 4), ("loop.glb", 4)],
    );
    let arm = AnimationTargetId::from_name(&Name::new("arm"));
    for file in ["manual.glb", "loop.glb"] {
        animation(&mut app, file, arm, [1.0, 0.1]);
    }
    let [_, root] = drawn(&mut app, tank_type);
    let runs = |app: &App| {
        let states = app.world().get::<LookStates>(root).unwrap();
        states.draws.iter().map(DrawShow::run).collect::<Vec<_>>()
    };
    let frames = |app: &App| {
        let states = app.world().get::<LookStates>(root).unwrap();
        let playing = states.draws.iter().map(DrawShow::playing);
        playing.map(|playing| playing?.1).collect::<Vec<_>>()
    };
    // The frame that drew it started each clip's clock, the manual one at its last frame, 3; the
    // draw of no clip settles at once.
    assert_eq!(runs(&app), [Moving, Moving, Settling, Moving]);
    assert_eq!(frames(&app), [Some(0.0), Some(3.0), None, Some(0.0)]);
    // A tenth of a second, 3 frames: the once clip ends, and moves still, its animation not
    // loaded; the manual one settles where it stands; the loop wraps at its last frame, to 0.
    step(&mut app, 100);
    assert_eq!(runs(&app), [Moving, Settling, Held, Moving]);
    assert_eq!(frames(&app), [Some(3.0), Some(3.0), None, Some(0.0)]);
    step(&mut app, 100);
    assert_eq!(runs(&app), [Moving, Held, Held, Moving]);
    // Its animation loaded, the once clip settles, and is held.
    animation(&mut app, "once.glb", arm, [1.0, 0.1]);
    step(&mut app, 0);
    assert_eq!(runs(&app), [Settling, Held, Held, Moving]);
    step(&mut app, 0);
    assert_eq!(runs(&app), [Held, Held, Held, Moving]);
}

#[test]
fn a_state_of_idle_clips_draws_another_as_each_completes() {
    let idle = r#"
        [units.man]
        draws = [{ states = [{ sets = [[]], models = [{ model = "man.glb" }], animation = { clips = [
            { animation = "a.glb" }, { animation = "b.glb" },
        ], idle = true, mode = "once" } }] }]
    "#;
    let (mut app, man_type) = looks_app(idle, "man");
    // Each clip of 3 frames.
    timings(&mut app, &[("a.glb", 3), ("b.glb", 3)]);
    let [_, root] = drawn(&mut app, man_type);
    let playing = |app: &App| app.world().get::<LookStates>(root).unwrap().draws[0].playing();
    // One clip plays from its first frame; a tenth of a second plays it to its last, 2; the next
    // frame, the other starts at its first.
    let (first, frame) = playing(&app).unwrap();
    assert_eq!(frame, Some(0.0));
    step(&mut app, 100);
    assert_eq!(playing(&app), Some((first, Some(2.0))));
    step(&mut app, 0);
    assert_eq!(playing(&app), Some((1 - first, Some(0.0))));
    // Each completion draws the other, never the one it played.
    for _ in 0..4 {
        let (before, _) = playing(&app).unwrap();
        step(&mut app, 100);
        step(&mut app, 0);
        assert_eq!(playing(&app).unwrap().0, 1 - before);
    }
}

#[test]
fn a_clip_hides_its_pivots_own_meshes_in_its_frames_but_those_its_look_hides() {
    use Visibility::{Hidden, Inherited};
    let mut world = World::new();
    let [player, arm, flag] = [(); 3].map(|()| world.spawn(Inherited).id());
    // The arm's own meshes, its arm and its flag, which the look hides; the clip hides the arm at
    // frames 1 and 2, and a leg the model lacks.
    let dressed = Dressed::hiding(
        vec![flag],
        Some(ModelPivots {
            player,
            meshes: vec![PivotMeshes {
                pivot: "arm".to_owned(),
                meshes: vec![arm, flag],
            }],
        }),
    );
    world.entity_mut(flag).insert(Hidden);
    let hidden_at = |pivot: &str| HiddenPivot {
        pivot: pivot.to_owned(),
        runs: vec![[1, 3]],
    };
    let timing = ClipTiming {
        frames: 4,
        rate: 30,
        hidden: vec![hidden_at("leg"), hidden_at("arm")],
    };
    let clip = LookClip {
        graph: Handle::default(),
        node: AnimationNodeIndex::new(0),
        animation: AssetId::default(),
        timing: Handle::default(),
    };
    let mut clip_hidden = ClipHidden::default();
    let mut scratch = Vec::new();
    let mut visibilities = |clip_hidden: &mut ClipHidden, frame| {
        let mut state = SystemState::<Query<'_, '_, &'static mut Visibility>>::new(&mut world);
        let mut query = state.get_mut(&mut world).unwrap();
        let mut hiding = ClipHiding {
            scratch: &mut scratch,
            visibilities: &mut query,
        };
        let pose = ClipPose {
            clip: &clip,
            timing: &timing,
            seconds: 0.0,
            frame,
        };
        hiding.hide(&dressed, clip_hidden, pose);
        [arm, flag].map(|node| *world.get::<Visibility>(node).unwrap())
    };
    // Frame 0 hides none; frames 1 and 2 the arm, the flag hidden by the look all along; frame 3
    // shows the arm again. The clip's arm, its second hidden pivot, is the model's first pivot.
    assert_eq!(visibilities(&mut clip_hidden, 0), [Inherited, Hidden]);
    assert_eq!(
        clip_hidden.pivots,
        [ClipPivot {
            hidden: 1,
            pivot: 0
        }]
    );
    assert_eq!(clip_hidden.timing, Some(clip.timing.id()));
    assert_eq!(visibilities(&mut clip_hidden, 1), [Hidden, Hidden]);
    assert_eq!(clip_hidden.meshes, [arm]);
    assert_eq!(visibilities(&mut clip_hidden, 2), [Hidden, Hidden]);
    assert_eq!(visibilities(&mut clip_hidden, 3), [Inherited, Hidden]);
    assert!(clip_hidden.meshes.is_empty());
}

#[test]
fn a_rising_states_models_sink_by_the_share_of_their_site_not_yet_built() {
    let rising = r#"
        [units.depot]
        draws = [{ states = [{ sets = [[]], models = [{ model = "depot.glb" }], rise = "4" }] }]
    "#;
    let (mut app, depot_type) = looks_app(rising, "depot");
    // A site of 4 ticks, a tick built.
    let site = Site::new(SiteStart {
        action: ActionId::new(0),
        rank: Rank::FIRST,
        time: Num::int(4),
        gain: Num::ZERO,
        paid: &[],
        holder: None,
    });
    let mut progress = SiteProgress::default();
    progress.grow(&site, Num::ONE);
    let [unit, root] = drawn(&mut app, (depot_type, site.clone(), progress));
    step(&mut app, 0);
    let sunk = |app: &App| {
        let model = app.world().get::<Children>(root).unwrap()[0];
        app.world().get::<Transform>(model).unwrap().translation.y
    };
    // A quarter built: 3 of its 4 m below its place; three quarters, 1 m.
    assert_eq!(sunk(&app), -3.0);
    progress.grow(&site, Num::int(2));
    app.world_mut().entity_mut(unit).insert(progress);
    step(&mut app, 0);
    assert_eq!(sunk(&app), -1.0);
    // Complete, a site no more: at its place.
    app.world_mut()
        .entity_mut(unit)
        .remove::<(Site, SiteProgress)>();
    step(&mut app, 0);
    assert_eq!(sunk(&app), 0.0);
    // Sold at tick 10 over 4 ticks, it sinks as its sale runs: at tick 10 at its place; at tick
    // 11, a quarter run, 1 m below; at tick 14 and past, all 4 m.
    let sold = Sold::new(Tick::new(10), Ticks::new(4));
    app.world_mut().entity_mut(unit).insert(sold);
    let at = |app: &mut App, tick: u64| {
        app.insert_resource(SimTick::new(Tick::new(tick)));
        step(app, 0);
        sunk(app)
    };
    assert_eq!(
        [10, 11, 14, 20].map(|tick| at(&mut app, tick)),
        [0.0, -1.0, -4.0, -4.0]
    );
}

#[test]
fn a_docks_boxes_show_its_nodes_share_rounded_up_as_it_is_taken() {
    let dock = r#"
        [units.dock]
        draws = [{ states = [{ sets = [[]], models = [{ model = "dock.glb", stock = [["box01"], ["box02", "crate"]] }] }] }]
    "#;
    let (mut app, dock_type) = looks_app(dock, "dock");
    let mut book = ById::<UnitType, Node>::default().reopen();
    book.set(dock_type, Node::new(4));
    app.insert_resource(book.build());
    let [unit, root] = drawn(&mut app, (dock_type, Node::new(4)));
    let hidden = |app: &mut App, take: u32| {
        let mut node = app.world_mut().get_mut::<Node>(unit).unwrap();
        if let Some(take) = NonZeroU32::new(take) {
            node.take(take);
        }
        step(app, 0);
        let model = app.world().get::<Children>(root).unwrap()[0];
        let nodes = *app.world().get::<LookNodes>(model).unwrap();
        let hidden = nodes.hidden(app.world().resource::<LookScenes>());
        hidden.into_iter().map(str::to_owned).collect::<Vec<_>>()
    };
    // Of 2 boxes, ⌈2 × left / 4⌉ show: full, both; 3 left, 1.5, so both; 2 left, 1, the second
    // hidden with its crate; 1 left, 0.5, so 1; none left, both hidden.
    assert!(hidden(&mut app, 0).is_empty());
    assert!(hidden(&mut app, 1).is_empty());
    assert_eq!(hidden(&mut app, 1), ["box02", "crate"]);
    assert_eq!(hidden(&mut app, 1), ["box02", "crate"]);
    assert_eq!(hidden(&mut app, 1), ["box01", "box02", "crate"]);
}

#[test]
fn a_sales_share_runs_from_its_start_to_its_end_through_each_tick() {
    // A sale of 180 ticks from tick 10: half run at tick 100; 179.5 of 180 halfway through tick
    // 189; all at 190 and past; and of no time, all at once.
    let sold = Sold::new(Tick::new(10), Ticks::new(180));
    let share = |tick, fraction| sold_share(sold, Tick::new(tick), fraction);
    assert_eq!(
        [
            share(10, 0.0),
            share(100, 0.0),
            share(189, 0.5),
            share(190, 0.0),
            share(400, 0.9)
        ],
        [0.0, 0.5, 179.5 / 180.0, 1.0, 1.0]
    );
    let none = Sold::new(Tick::new(10), Ticks::ZERO);
    assert_eq!(sold_share(none, Tick::new(10), 0.0), 1.0);
}
