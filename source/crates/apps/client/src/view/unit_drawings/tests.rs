use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};
use std::time::Duration;

use bevy::animation::AnimationClip;
use bevy::animation::graph::AnimationGraph;
use bevy::app::{App, FixedPostUpdate};
use bevy::asset::AssetApp;
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::world::World;
use bevy::time::{Fixed, TimeUpdateStrategy};
use bevy::world_serialization::{WorldAsset, WorldAssetRoot};
use campfire_actions::{ActionSlots, SlotKind};
use campfire_client_files::{
    ClientModel, ClientUnit, ClientUnits, ClientUnitsFields, LookDraw, LookVariation, ModelScale,
    ModelTop, SwayFrame, SwayLook, SwayLookFields,
};
use campfire_common::{DeclaredName, Tick};
use campfire_declarations::ByIdBuilder;
use campfire_host::{ShownAt, ShownTick};
use campfire_math::Num;
use campfire_names::MatchNames;
use campfire_sim::IdAllocator;
use campfire_units::{
    BodyForm, BodyShape, HeightGrid, Layer, TypeOrigin, TypeOriginBook, Variations,
};
use campfire_values::{ActionId, PackageIndex, PackagePath, Rank, TagSet, Team};

use super::*;
use crate::test_app;
use crate::view::client_data::ClientLoad;
use crate::view::drawing::TearOff;
use crate::view::glide::FrameClock;
use crate::view::ground_heights::GroundHeights;
use crate::view::look_states::LookStatesPlugin;
use crate::view::match_colors::Paint;
use crate::view::trailing::Trailing;
use crate::view::unit_looks::LookTypes;
use crate::view::unit_looks::look_model::LookNodes;
use crate::view::unit_looks::look_scenes::LookScenes;
use crate::view::wearer::Wearer;

/// A unit type the client data draws with no model, as every type of a view with no looks: its
/// units take the figure of their team.
const UNDRAWN: UnitType = UnitType::new(0);

/// A view with no window and an empty selection, whose clock moves only as a test sets it.
fn view() -> App {
    test_app::match_view(|_| {})
}

/// A spot at `point`, turned none, as a unit of no facing stands.
const fn still(point: Vec3) -> Spot {
    Spot { point, yaw: 0.0 }
}

/// The root of `entity`'s drawing, its glide, and where it stands.
fn root(world: &World, entity: Entity) -> (Entity, Glide, Vec3) {
    let root = world.get::<Drawing>(entity).unwrap().root();
    let glide = *world.get::<Glide>(root).unwrap();
    (
        root,
        glide,
        world.get::<Transform>(root).unwrap().translation,
    )
}

/// The figure of `entity`'s drawing: its material, and its pose over the root.
fn figure(world: &World, entity: Entity) -> (Handle<StandardMaterial>, Transform) {
    let root = world.get::<Drawing>(entity).unwrap().root();
    let figure = world.get::<Look>(root).unwrap().figure;
    let material = world
        .get::<MeshMaterial3d<StandardMaterial>>(figure)
        .unwrap();
    (material.0.clone(), *world.get::<Transform>(figure).unwrap())
}

#[test]
fn a_drawing_follows_its_units_clock_and_goes_with_it() {
    let mut app = view();
    let mut ids = IdAllocator::default();
    let team = Team::new(0);
    let predicted = app
        .world_mut()
        .spawn((
            ids.allocate(),
            BodyUnit,
            Position::from((2, 0, 3)),
            team,
            UNDRAWN,
        ))
        .id();
    let received = app
        .world_mut()
        .spawn((
            ids.allocate(),
            BodyUnit,
            Position::from((0, 0, 0)),
            team,
            UNDRAWN,
            Unpredicted,
        ))
        .id();
    // The received unit holds two slots, and the client's own none.
    let weapon = |at| (ActionId::new(at), SlotKind::new(0), Some(Rank::FIRST));
    let slots = ActionSlots::new([weapon(0), weapon(1)]);
    let times = SlotTimes::ready(&slots);
    app.world_mut().entity_mut(received).insert((slots, times));
    app.update();
    let world = app.world();
    // A drawing of a unit of slots is spawned with its sight of the unit's shots, of no shot
    // yet, and one of a unit of none holds none.
    let sight = |unit| world.get::<FireSeen>(root(world, unit).0);
    assert!(sight(predicted).is_none());
    let seen = sight(received).unwrap();
    assert_eq!([seen.fired(0), seen.fired(1), seen.fired(2)], [None; 3]);
    // The client's own unit wears its own color, the received one its team's.
    let palette = world.resource::<Palette>();
    assert_eq!(figure(world, predicted).0, palette.own);
    assert_eq!(figure(world, received).0, palette.worn[0]);
    let (first, glide, at) = root(world, predicted);
    assert_eq!(
        (glide, at),
        (
            Glide::ticked(still(Vec3::new(2.0, 0.0, 3.0))),
            Vec3::new(2.0, 0.0, 3.0)
        )
    );
    let figure = world.get::<Look>(first).unwrap().figure;
    assert!(world.get::<Children>(first).unwrap().contains(&figure));
    assert!(world.get::<Figure>(figure).is_some());
    assert_eq!(
        root(world, received).1,
        Glide::rest(still(Vec3::ZERO), Follows::Receipts(Tick::new(0)))
    );

    // The predicted unit moves to x = 4 in a tick; the received one's new place, x = 2, arrives
    // in the state before tick 2, the client showing the instant of tick 0. Neither drawing
    // moves: the predicted one stands at its place after the tick before last, the received one
    // at its state of tick 0.
    *app.world_mut().get_mut::<Position>(predicted).unwrap() = Position::from((4, 0, 3));
    app.world_mut().run_schedule(FixedPostUpdate);
    *app.world_mut().get_mut::<Position>(received).unwrap() = Position::from((2, 0, 0));
    let show = |app: &mut App, tick, share| {
        let at = ShownAt::new(Tick::new(tick), share);
        app.insert_resource(ShownTick::new(Some(at)));
    };
    app.insert_resource(ReceivedTick::new(Some(Tick::new(2))));
    show(&mut app, 0, Num::ZERO);
    app.update();
    let world = app.world();
    let ticked = Glide::Ticked {
        before: still(Vec3::new(2.0, 0.0, 3.0)),
        last: still(Vec3::new(4.0, 0.0, 3.0)),
    };
    assert_eq!(root(world, predicted).1, ticked);
    assert_eq!(root(world, predicted).2, Vec3::new(2.0, 0.0, 3.0));
    assert_eq!(root(world, received).2, Vec3::ZERO);

    // Half a tick of 1/64 s, 7.8125 ms, exact in binary, the client showing the instant of tick
    // 1: the predicted one half way by the fixed clock's share of its next tick, the received one
    // half way of the 2 ticks between its states.
    let half = app.world().resource::<Time<Fixed>>().timestep() / 2;
    assert_eq!(
        half,
        Duration::from_micros(7_812) + Duration::from_nanos(500)
    );
    app.insert_resource(TimeUpdateStrategy::ManualDuration(half));
    show(&mut app, 1, Num::ZERO);
    app.update();
    let world = app.world();
    assert_eq!(root(world, predicted).2, Vec3::new(3.0, 0.0, 3.0));
    assert_eq!(root(world, received).2, Vec3::new(1.0, 0.0, 0.0));

    // The received unit turns to face 90° in the same state: its stop of tick 2 takes the yaw,
    // π/2, which it turns to over the 2 ticks, π/4 at tick 1.
    app.world_mut()
        .entity_mut(received)
        .insert(Facing::of(Num::int(90)));
    app.update();
    let glide = root(app.world(), received).1;
    let clock = |tick| FrameClock {
        timestep: half * 2,
        fraction: 0.0,
        shown: Some(ShownAt::new(Tick::new(tick), Num::ZERO)),
    };
    assert_eq!(
        glide.at(clock(2)),
        Spot {
            point: Vec3::new(2.0, 0.0, 0.0),
            yaw: FRAC_PI_2
        }
    );
    // The yaw's lerp rounds by an ulp of π/4.
    let yaw = glide.at(clock(1)).yaw;
    assert!((yaw - FRAC_PI_4).abs() < 1e-6, "{yaw}");

    // Gone, a unit takes its whole drawing along; but the received one's, which has still to
    // glide to its state of tick 2, trails there, and goes once the client shows it.
    app.world_mut().despawn(predicted);
    app.world_mut().despawn(received);
    app.update();
    let world = app.world_mut();
    assert_eq!(world.query::<&DrawingOf>().iter(world).count(), 0);
    let trailing = world
        .query_filtered::<&Transform, With<Trailing>>()
        .single(world);
    assert_eq!(trailing.unwrap().translation, Vec3::new(1.0, 0.0, 0.0));
    assert_eq!(world.query::<&Figure>().iter(world).count(), 1);
    show(&mut app, 2, Num::ZERO);
    app.update();
    let world = app.world_mut();
    assert_eq!(world.query::<&Trailing>().iter(world).count(), 0);
    assert_eq!(world.query::<&Figure>().iter(world).count(), 0);

    // A drawing torn off its unit stands where it stood, glides no more and outlives the unit,
    // which is drawn no more (12-client.md, An aircraft's death falls as a wreck).
    let unit = app
        .world_mut()
        .spawn((
            ids.allocate(),
            BodyUnit,
            Position::from((1, 0, 0)),
            team,
            UNDRAWN,
        ))
        .id();
    app.update();
    let (torn, _, at) = root(app.world(), unit);
    app.world_mut()
        .commands()
        .queue(TearOff { unit, root: torn });
    *app.world_mut().get_mut::<Position>(unit).unwrap() = Position::from((5, 0, 0));
    app.update();
    let world = app.world_mut();
    assert_eq!(world.query::<&DrawingOf>().iter(world).count(), 0);
    assert!(world.get::<Undrawn>(unit).is_some());
    assert!(world.get::<Glide>(torn).is_none());
    assert_eq!(world.get::<Transform>(torn).unwrap().translation, at);
    world.despawn(unit);
    app.update();
    assert!(
        app.world()
            .get::<Figure>(app.world().get::<Look>(torn).unwrap().figure)
            .is_some()
    );
}

#[test]
fn a_unit_out_of_the_world_is_not_drawn_until_it_comes_back() {
    // A rider leaves the world as it enters its container, and its drawing hides; as it leaves
    // the container, its drawing shows again.
    let mut app = view();
    let mut ids = IdAllocator::default();
    let unit = (
        ids.allocate(),
        BodyUnit,
        Position::from((2, 0, 3)),
        Team::new(0),
        UNDRAWN,
    );
    let rider = app.world_mut().spawn(unit).id();
    app.update();
    let shown = |app: &App| {
        let (root, ..) = root(app.world(), rider);
        *app.world().get::<Visibility>(root).unwrap()
    };
    assert_eq!(shown(&app), Visibility::Inherited);
    app.world_mut().entity_mut(rider).insert(Disabled);
    assert_eq!(shown(&app), Visibility::Hidden);
    app.world_mut().entity_mut(rider).remove::<Disabled>();
    assert_eq!(shown(&app), Visibility::Inherited);
}

#[test]
fn a_drawing_shows_its_unit_as_it_stands_after_a_rollback() {
    let mut app = view();
    let unit = app
        .world_mut()
        .spawn((
            IdAllocator::default().allocate(),
            BodyUnit,
            Position::from((0, 0, 0)),
            Team::new(1),
            UNDRAWN,
        ))
        .id();
    app.update();
    // The unit is the client's own, as only those roll back.
    let (alive, standing) = figure(app.world(), unit);
    let dead = app.world().resource::<Palette>().dead.clone();
    assert_eq!(alive, app.world().resource::<Palette>().own);
    assert_eq!(standing.rotation, Quat::IDENTITY);
    // A structure's capsule of radius 0.9 lies with its axis 0.9 over the ground.
    let lying =
        Transform::from_translation(Vec3::Y * 0.9).with_rotation(Quat::from_rotation_z(FRAC_PI_2));
    app.world_mut().entity_mut(unit).insert(Dead);
    app.update();
    assert_eq!(figure(app.world(), unit), (dead.clone(), lying));
    // A rollback across the death takes `Dead` away and gives it back in one frame: the unit is
    // still dead.
    app.world_mut()
        .entity_mut(unit)
        .remove::<Dead>()
        .insert(Dead);
    app.update();
    assert_eq!(figure(app.world(), unit), (dead, lying));
    app.world_mut().entity_mut(unit).remove::<Dead>();
    app.update();
    assert_eq!(figure(app.world(), unit), (alive, standing));
}

#[test]
fn a_unit_leans_its_top_towards_its_target() {
    // Towards +x: the top, (0, 1, 0), turns by 0.35 rad to (sin 0.35, cos 0.35, 0).
    let from = Vec3::new(1.0, 0.0, 2.0);
    let top = lean_toward(from, Vec3::new(5.0, 0.0, 2.0)) * Vec3::Y;
    let expected = Vec3::new(LEAN.sin(), LEAN.cos(), 0.0);
    // A rotation in f32 rounds each component to some ulps of 1, below 1e-6.
    assert!(top.abs_diff_eq(expected, 1e-6), "{top}");
    // Towards −z, whatever the target's height: the top to (0, cos 0.35, −sin 0.35).
    let top = lean_toward(from, Vec3::new(1.0, 3.0, -4.0)) * Vec3::Y;
    let expected = Vec3::new(0.0, LEAN.cos(), -LEAN.sin());
    assert!(top.abs_diff_eq(expected, 1e-6), "{top}");
    // On one spot, no lean.
    assert_eq!(lean_toward(from, from), Quat::IDENTITY);
}

#[test]
fn a_unit_of_a_type_with_models_is_drawn_by_them_turned_its_way_at_its_height() {
    let mut app = view();
    app.add_plugins(LookStatesPlugin);
    test_app::at_rate(&mut app, 30);
    app.init_asset::<AnimationClip>();
    app.init_asset::<AnimationGraph>();
    app.init_asset::<WorldAsset>();
    // Ground 8 samples high everywhere, a step of 0.5 m: 4 m under every point.
    let grid = HeightGrid::new(
        [Num::int(-10), Num::int(-10)],
        Num::int(10),
        Num::from_bits(1 << (Num::FRAC_BITS - 1)),
        4,
        vec![8; 16],
    )
    .unwrap();
    // The tank's model is 2.5 m tall; the pit's is drawn under its origin; the shed's file gives
    // no top.
    let model = |name: &str, hide: &[&str], top: Option<f32>| ClientModel {
        rounds: Vec::new(),
        stock: Vec::new(),
        model: PackagePath::parse(&format!("client/models/{name}.glb")).unwrap(),
        scale: ModelScale::new(1.25).unwrap(),
        hide: hide.iter().map(|&node| node.to_owned()).collect(),
        top: top.and_then(ModelTop::new),
        upgrades: Vec::new(),
        bone: None,
    };
    let names = ["tank", "sound", "pit", "shed", "technical"];
    let models = [
        vec![model("tank", &["tank.flash"], Some(2.5))],
        Vec::new(),
        vec![model("pit", &[], Some(-1.0))],
        vec![model("shed", &[], None)],
        vec![model("technical", &[], Some(1.0))],
    ];
    // The technical's two variations, the second's model 1.5 m tall.
    let variation = |name: &str, top: f32| LookVariation {
        draws: vec![LookDraw::still(vec![model(name, &[], Some(top))])],
        turret: None,
        turret_pitch: None,
        tires: None,
    };
    let mut units: BTreeMap<_, _> = names
        .into_iter()
        .zip(models)
        .map(|(name, models)| (DeclaredName::new(name).unwrap(), ClientUnit::still(models)))
        .collect();
    let technical = units.get_mut("technical").unwrap();
    technical.variations = vec![variation("chassis_one", 0.5), variation("chassis_two", 1.5)];
    // The shed sways in its own frame.
    let sway = SwayLook::new(SwayLookFields {
        toward: [Num::ONE, Num::ZERO],
        frame: SwayFrame::Own,
        lean: Num::ONE,
        swing: Num::ONE,
        period_s: Num::ONE,
        spread: Num::ONE,
    })
    .unwrap();
    units.get_mut("shed").unwrap().sway = Some(sway);
    let looks = ClientUnits::new(ClientUnitsFields {
        units,
        ..ClientUnitsFields::default()
    })
    .unwrap();
    let data = ClientLoad::of_looks([looks]);
    app.insert_resource(GroundHeights::of(grid, None));
    let origins: TypeOriginBook = names
        .map(|name| TypeOrigin {
            package: PackageIndex::MODE,
            name: name.into(),
        })
        .into_iter()
        .collect();
    let technical_type = origins.iter().nth(4).unwrap().0;
    let form = BodyForm::new(BodyShape::circle(Num::ONE).unwrap(), Layer::FIRST);
    let mut variations = ByIdBuilder::default();
    variations.set(technical_type, Variations::new([form, form]).unwrap());
    let variations = variations.build();
    let names = MatchNames::default();
    let types = LookTypes {
        origins: &origins,
        variations: Some(&variations),
        names: &names,
    };
    let mut scenes = LookScenes::default();
    let looks = UnitLooks::of(types, &data, &mut scenes);
    app.insert_resource(looks);
    app.insert_resource(scenes);
    app.insert_resource(data);
    let [unit_type, sound_type, pit_type, shed_type] =
        [0, 1, 2, 3].map(|at| origins.iter().nth(at).unwrap().0);
    // The tank stands 2 m above the ground at (3, 0), turned 90°; a sound beside it.
    let position = Position::from((3, 2, 0));
    let mut ids = IdAllocator::default();
    let unit = app
        .world_mut()
        .spawn((
            ids.allocate(),
            BodyUnit,
            position,
            Team::new(0),
            unit_type,
            Facing::of(Num::int(90)),
        ))
        .id();
    let [sound, pit, shed] = [sound_type, pit_type, shed_type].map(|unit_type| {
        app.world_mut()
            .spawn((
                ids.allocate(),
                BodyUnit,
                Position::from((5, 0, 0)),
                Team::new(0),
                unit_type,
            ))
            .id()
    });
    // A technical of the second variation beside them.
    let technical = app
        .world_mut()
        .spawn((
            ids.allocate(),
            BodyUnit,
            Position::from((7, 0, 0)),
            Team::new(0),
            technical_type,
            Variation::new(1),
        ))
        .id();
    app.update();
    let world = app.world();
    // The sound's look has no models: its drawing stands where it does, of no shape, figure or
    // model, so nothing draws it and nothing points at it.
    let (quiet, _, at) = root(world, sound);
    assert_eq!(at, Vec3::new(5.0, 4.0, 0.0));
    assert!(world.get::<UnitShape>(quiet).is_none() && world.get::<Look>(quiet).is_none());
    assert!(world.get::<Children>(quiet).is_none());
    // Its root stands at the ground's 4 m and its own 2 m, turned a quarter about y, with its
    // shape and no figure, and turns as its unit faces; its one child is its model, at its scale
    // of 1.25, with the node its look hides, painted by its team.
    let (root, _, translation) = root(world, unit);
    assert_eq!(translation, Vec3::new(3.0, 6.0, 0.0));
    assert!(world.get::<UnitShape>(root).is_some() && world.get::<Look>(root).is_none());
    assert!(world.get::<Turns>(root).is_some());
    let turn = Quat::from_rotation_y(90.0_f32.to_radians());
    let turned = world.get::<Transform>(root).unwrap().rotation;
    assert!(turned.abs_diff_eq(turn, 1e-6), "{turned}");
    let children = world.get::<Children>(root).unwrap();
    assert_eq!(children.len(), 1);
    let model = world.entity(children[0]);
    assert!(model.get::<WorldAssetRoot>().is_some());
    let nodes = *model.get::<LookNodes>().unwrap();
    assert_eq!(nodes.hidden(world.resource::<LookScenes>()), ["tank.flash"]);
    let transform = model.get::<Transform>().unwrap();
    assert_eq!(transform.rotation, Quat::IDENTITY);
    assert_eq!(transform.scale, Vec3::splat(1.25));
    assert_eq!(
        model.get::<Paint>(),
        Some(&Paint::of(Wearer::Team(Team::new(0)), TagSet::default()))
    );

    // A drawing of models stands as tall as their top as the file gives it, from its first
    // frame: the tank 2.5 m; the pit, drawn under its origin, 0; the shed, of no top, as a
    // structure of no walk and no avatar, 3.8 m.
    let height = |unit| {
        let root = world.get::<Drawing>(unit).unwrap().root();
        world.get::<UnitShape>(root).unwrap().height
    };
    assert_eq!([unit, pit, shed].map(height), [2.5, 0.0, 3.8]);

    // The shed's drawing sways by factors its unit draws, turned by its sway at the time drawn,
    // from its rest unturned; the tank's sways none.
    let swaying = world.get::<Drawing>(shed).unwrap().root();
    let drawn_sway = *world.get::<DrawingSway>(swaying).unwrap();
    let mut dice = ViewDice::new(shed.to_bits());
    assert_eq!(drawn_sway, DrawingSway::new(&sway, &mut dice));
    let elapsed = world.resource::<Time<ViewClock>>().elapsed();
    let swayed = world.get::<Transform>(swaying).unwrap().rotation;
    assert_eq!(swayed, drawn_sway.turn(Quat::IDENTITY, elapsed));
    assert!(world.get::<DrawingSway>(root).is_none());

    // The technical draws its second variation's model, as tall as its 1.5 m, not its look's
    // own (12-client.md, A look varies by its unit's variation).
    let drawn = world.get::<Drawing>(technical).unwrap().root();
    let model = world.get::<Children>(drawn).unwrap()[0];
    let scene = &world.get::<WorldAssetRoot>(model).unwrap().0;
    let path = scene.path().unwrap().to_string();
    assert_eq!(path, "package://0/client/models/chassis_two.glb#Scene0");
    assert_eq!(height(technical), 1.5);

    // Its glide turns a turned root back to its yaw, and one its chassis poses past its yaw by
    // its chassis's turn, lifted by its chassis's height.
    let leaned = Quat::from_rotation_y(FRAC_PI_2) * Quat::from_rotation_x(0.25);
    let turn_by_hand = |app: &mut App| {
        app.world_mut().get_mut::<Transform>(root).unwrap().rotation = leaned;
        app.update();
        *app.world().get::<Transform>(root).unwrap()
    };
    let standing = turn_by_hand(&mut app);
    assert!(standing.rotation.abs_diff_eq(turn, 1e-6));
    let tilt = Quat::from_rotation_z(0.125);
    let pose = ChassisPose {
        turn: tilt,
        height: 0.5,
    };
    app.world_mut().entity_mut(root).insert(pose);
    let posed = turn_by_hand(&mut app);
    assert!(posed.rotation.abs_diff_eq(turn * tilt, 1e-6), "{posed:?}");
    assert_eq!(posed.translation, standing.translation + Vec3::Y * 0.5);
    // A pose at rest leaves its transform unwritten, frame after frame.
    let changed = |app: &App| {
        let root = app.world().entity(root);
        root.get_ref::<Transform>().unwrap().last_changed()
    };
    let written = changed(&app);
    app.update();
    app.update();
    assert_eq!(changed(&app), written);
}
