use std::collections::BTreeMap;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

use bevy::app::App;
use bevy::asset::AssetApp;
use bevy::ecs::hierarchy::Children;
use bevy::math::{Quat, Vec3};
use bevy::world_serialization::{WorldAsset, WorldAssetRoot};
use campfire_actions::ShotDamage;
use campfire_client_files::{ClientModel, ClientUnit, ClientUnits, ClientUnitsFields, ModelScale};
use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_names::MatchNames;
use campfire_projectiles::{Flight, Payload};
use campfire_sim::IdAllocator;
use campfire_units::{TypeOrigin, TypeOriginBook};
use campfire_values::{ActionId, DamageKind, PackageIndex, PackagePath, Rank};

use super::*;
use crate::test_app;
use crate::view::client_data::ClientLoad;
use crate::view::effects::chassis_run::ChassisPose;
use crate::view::shot_dress::SHOT_HEIGHT;
use crate::view::unit_looks::look_scenes::LookScenes;
use crate::view::unit_looks::{LookTypes, UnitLooks};

#[test]
fn a_projectile_is_drawn_at_its_height_by_its_models_turned_along_its_step_or_as_a_ball() {
    let mut app = test_app::match_view(|_| {});
    app.init_asset::<WorldAsset>();
    let shell = ClientUnit::still(vec![ClientModel {
        rounds: Vec::new(),
        stock: Vec::new(),
        model: PackagePath::parse("client/models/shell.glb").unwrap(),
        scale: ModelScale::new(2.0).unwrap(),
        hide: Vec::new(),
        top: None,
        upgrades: Vec::new(),
        bone: None,
    }]);
    let units = BTreeMap::from([(DeclaredName::new("shell").unwrap(), shell)]);
    let looks = ClientUnits::new(ClientUnitsFields {
        units,
        ..ClientUnitsFields::default()
    });
    let data = ClientLoad::of_looks([looks.unwrap()]);
    let origins: TypeOriginBook = ["shell", "bolt"]
        .map(|name| TypeOrigin {
            package: PackageIndex::MODE,
            name: name.into(),
        })
        .into_iter()
        .collect();
    let names = MatchNames::default();
    let types = LookTypes {
        origins: &origins,
        variations: None,
        names: &names,
    };
    let mut scenes = LookScenes::default();
    let looks = UnitLooks::of(types, &data, &mut scenes);
    app.insert_resource(looks);
    app.insert_resource(scenes);
    app.insert_resource(data);
    let [(shell_type, _), (bolt_type, _)] = [0, 1].map(|at| origins.iter().nth(at).unwrap());
    let mut ids = IdAllocator::default();
    let source = ids.allocate();
    let flight = Flight::Homing { target: source };
    let payload = Payload::Attack(ShotDamage {
        action: ActionId::new(0),
        amount: Num::ONE,
        outer: None,
        kind: DamageKind::new(0),
        rank: Rank::FIRST,
        roll: Num::ZERO,
    });
    let projectile = || Projectile::new(source, flight, payload).unwrap();
    // A shell 3 m up at (1, 0); a bolt of no look beside it.
    let shell = app
        .world_mut()
        .spawn((
            ids.allocate(),
            Position::from((1, 3, 0)),
            shell_type,
            projectile(),
        ))
        .id();
    let bolt = app
        .world_mut()
        .spawn((
            ids.allocate(),
            Position::from((4, 0, 0)),
            bolt_type,
            projectile(),
        ))
        .id();
    app.update();
    // The shell's root stands at its height, unturned, over its one model at its scale.
    let shell_root = app.world().get::<Drawing>(shell).unwrap().root();
    let at = app
        .world()
        .get::<Transform>(shell_root)
        .unwrap()
        .translation;
    assert_eq!(at, Vec3::new(1.0, 3.0, 0.0));
    let world = app.world();
    assert_eq!(
        world.get::<Transform>(shell_root).unwrap().rotation,
        Quat::IDENTITY
    );
    let children = world.get::<Children>(shell_root).unwrap();
    assert_eq!(children.len(), 1);
    let model = world.entity(children[0]);
    assert!(model.get::<WorldAssetRoot>().is_some());
    assert_eq!(model.get::<Transform>().unwrap().scale, Vec3::splat(2.0));
    // It steps 3 m along +x and 3 m down, then 4 m along −z on the level: its `+x` turns 45°
    // below the level, then a quarter about the vertical, from `+x` towards `−z`.
    let turn = |app: &mut App, to: (i32, i32, i32)| {
        app.world_mut().entity_mut(shell).insert(Position::from(to));
        app.update();
        app.world().get::<Transform>(shell_root).unwrap().rotation
    };
    let down = turn(&mut app, (4, 0, 0));
    assert!(
        down.abs_diff_eq(Quat::from_rotation_z(-FRAC_PI_4), 1e-6),
        "{down}"
    );
    assert!((down * Vec3::X).abs_diff_eq(Vec3::new(1.0, -1.0, 0.0).normalize(), 1e-6));
    let level = turn(&mut app, (4, 0, -4));
    assert!(
        level.abs_diff_eq(Quat::from_rotation_y(FRAC_PI_2), 1e-6),
        "{level}"
    );
    // A step of no length keeps the turn.
    assert_eq!(turn(&mut app, (4, 0, -4)), level);
    // Once its chassis poses it, a step back along +z turns its heading half round, which its
    // chassis turns further.
    let tilt = Quat::from_rotation_x(0.25);
    let pose = ChassisPose {
        turn: tilt,
        height: 0.0,
    };
    app.world_mut().entity_mut(shell_root).insert(pose);
    let tilted = turn(&mut app, (4, 0, 0));
    let heading = app.world().get::<ShotHeading>(shell_root).unwrap().turn;
    assert!(
        heading.abs_diff_eq(Quat::from_rotation_y(-FRAC_PI_2), 1e-6),
        "{heading}"
    );
    assert!(tilted.abs_diff_eq(heading * tilt, 1e-6), "{tilted}");
    // The bolt is a ball at a chest's height over its place, which turns none.
    let world = app.world();
    let bolt_root = world.get::<Drawing>(bolt).unwrap().root();
    let at = world.get::<Transform>(bolt_root).unwrap().translation;
    assert_eq!(at, Vec3::new(4.0, 0.0, 0.0));
    assert!(world.get::<ShotHeading>(bolt_root).is_none());
    let ball = world.get::<Children>(bolt_root).unwrap()[0];
    assert_eq!(
        world.get::<Transform>(ball).unwrap().translation,
        Vec3::Y * SHOT_HEIGHT
    );
}
