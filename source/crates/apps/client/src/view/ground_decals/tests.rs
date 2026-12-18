use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::sync::Arc;

use bevy::asset::{Assets, Handle};
use bevy::color::Color;
use bevy::image::Image;
use bevy::math::Vec3;
use campfire_actions::AttackAim;
use campfire_client_files::{ClientUnits, HudFile, RadiusDecal, RadiusDecalFields};
use campfire_codec::Toml;
use campfire_math::{Num, Vec3 as SimVec3};
use campfire_names::MatchNames;
use campfire_sim::IdAllocator;
use campfire_units::{TypeOrigin, TypeOriginBook};
use campfire_values::{ActionId, Names, PackageIndex, PackagePath};

use crate::view::client_data::ClientLoad;
use crate::view::effects::group_mesh::{GroupKind, GroupMesh};
use crate::view::effects::particle_quads::GroupQuads;
use crate::view::ground_decals::{
    DecalFrame, DecalGroup, DecalId, DecalLook, DecalSources, GroundDecals, ShownDecal, SizedLook,
};
use crate::view::match_hud::MatchHud;

#[test]
fn the_decals_load_the_guards_each_actions_cursor_and_each_types_attack_a_group_a_texture() {
    // The HUD's guard decal is the first look; the bomb's and the scan's cursors, of one texture,
    // the next two, in one group; the train's look gives no cursor; the storm's attack the last.
    let text = r#"
        [units.storm]
        draws = []
        attack_decal = { radius = "200", decal = { texture = "client/textures/storm.ktx2", opacity = ["0.5", "1"], throb_ms = 1000 } }

        [actions.power_bomb]
        cursor = { radius = "170", decal = { texture = "client/textures/bomb.ktx2", color = [255, 0, 0], opacity = ["0", "1"], throb_ms = 2000 } }

        [actions.power_scan]
        cursor = { radius = "50", decal = { texture = "client/textures/bomb.ktx2", opacity = ["0.25", "0.75"], throb_ms = 500 } }

        [actions.train_ranger]
        key = "KeyR"
    "#;
    let load = ClientLoad::of_looks([Toml::parse::<ClientUnits>(text).unwrap()]);
    let origins: TypeOriginBook = [TypeOrigin {
        package: PackageIndex::MODE,
        name: "storm".into(),
    }]
    .into_iter()
    .collect();
    let storm = origins.iter().next().unwrap().0;
    let mut actions = Names::<ActionId>::default();
    let bomb = actions.add((PackageIndex::MODE, "power_bomb"));
    let scan = actions.add((PackageIndex::MODE, "power_scan"));
    let train = actions.add((PackageIndex::MODE, "train_ranger"));
    let mut names = MatchNames::default();
    names.set_table(Arc::new(actions));
    let guard = RadiusDecal::new(RadiusDecalFields {
        texture: PackagePath::parse("client/textures/guard.ktx2").unwrap(),
        color: Some([240, 240, 240]),
        opacity: [Num::ZERO, Num::ONE],
        throb_ms: NonZeroU32::new(1000).unwrap(),
    })
    .unwrap();
    let hud = MatchHud(HudFile {
        guard_cursor: Some(guard),
        ..HudFile::default()
    });
    let sources = DecalSources {
        origins: &origins,
        names: &names,
        load: &load,
        hud: &hud,
    };
    let mut images = Assets::<Image>::default();
    let mut loaded = BTreeMap::new();
    let mut order = Vec::new();
    let image = |package, path: &PackagePath| {
        order.push((package, path.as_str().to_owned()));
        let handle = loaded
            .entry(path.as_str().to_owned())
            .or_insert_with(|| images.add(Image::default()));
        handle.clone()
    };
    let mut made = 0;
    let decals = GroundDecals::of(sources, image, |_| {
        made += 1;
        Handle::default()
    });
    let mode = |path: &str| (PackageIndex::MODE, path.to_owned());
    assert_eq!(
        order,
        [
            mode("client/textures/guard.ktx2"),
            mode("client/textures/bomb.ktx2"),
            mode("client/textures/bomb.ktx2"),
            mode("client/textures/storm.ktx2"),
        ]
    );
    assert_eq!(made, 3);
    assert_eq!(decals.guard(), Some(DecalId(0)));
    let sized = |look, radius| {
        Some(SizedLook {
            look: DecalId(look),
            radius,
        })
    };
    assert_eq!(
        [
            decals.cursor(bomb),
            decals.cursor(scan),
            decals.cursor(train)
        ],
        [sized(1, 170.0), sized(2, 50.0), None]
    );
    assert_eq!(decals.attack(storm), sized(3, 200.0));
    let look = |group, color, opacity, throb_s| DecalLook {
        group,
        color,
        opacity,
        throb_s,
    };
    assert_eq!(
        decals.looks,
        [
            look(0, Some([240, 240, 240]), [0.0, 1.0], 1.0),
            look(1, Some([255, 0, 0]), [0.0, 1.0], 2.0),
            look(1, None, [0.25, 0.75], 0.5),
            look(2, None, [0.5, 1.0], 1.0),
        ]
    );
}

#[test]
fn a_decal_throbs_from_its_low_to_its_high_along_a_sine_of_its_period() {
    // Of 0.5 to 1 over 2 s: at its start, and a whole period on, sin 0 = 0 gives the middle,
    // 0.5 + 0.5 × ½ = 0.75; a quarter on, sin ½π = 1, its high; three quarters, sin 1½π = −1,
    // its low; a period of a high equal to its low holds it.
    let look = DecalLook {
        group: 0,
        color: None,
        opacity: [0.5, 1.0],
        throb_s: 2.0,
    };
    let opacity = |elapsed_s| look.opacity(elapsed_s);
    assert_eq!(
        [0.0, 0.5, 1.5, 2.0, 1000.0].map(opacity),
        [0.75, 1.0, 0.5, 0.75, 0.75]
    );
    let steady = DecalLook {
        opacity: [0.25, 0.25],
        ..look
    };
    assert_eq!(steady.opacity(0.5), 0.25);
}

#[test]
fn a_decal_lies_over_the_square_its_radius_bounds_of_its_color_or_its_owners() {
    // The first look, of the owner's color, shown about (10, 0, 20) at a radius of 2 m on level
    // ground of no grid: the square from (8, 18) to (12, 22), its texture stretched over it, in
    // two triangles, of the owner's blue at its opacity 0.75 at the throb's start; the second,
    // red, of a look in the same group, hidden, lays nothing.
    let look = |color| DecalLook {
        group: 0,
        color,
        opacity: [0.5, 1.0],
        throb_s: 2.0,
    };
    let mut decals = GroundDecals {
        looks: vec![look(None), look(Some([255, 0, 0]))],
        groups: vec![DecalGroup {
            texture: Handle::<Image>::default().id(),
            mesh: GroupMesh::new(Handle::default(), GroupKind::Marks),
            quads: GroupQuads::default(),
        }],
        ..GroundDecals::default()
    };
    let shown = |look, at| ShownDecal {
        sized: SizedLook {
            look: DecalId(look),
            radius: 2.0,
        },
        at,
    };
    let frame = DecalFrame {
        owners: Color::srgb(0.0, 0.0, 1.0),
        ground: None,
        elapsed_s: 0.0,
    };
    let at = Some(Vec3::new(10.0, 0.0, 20.0));
    decals.lay(&[shown(0, at), shown(1, None)], frame);
    let quads = &decals.groups[0].quads;
    assert_eq!(
        quads.positions,
        [
            [8.0, 0.0, 18.0],
            [12.0, 0.0, 18.0],
            [8.0, 0.0, 22.0],
            [12.0, 0.0, 22.0],
        ]
    );
    assert_eq!(quads.uvs, [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]]);
    assert_eq!(quads.colors, [[0.0, 0.0, 1.0, 0.75]; 4]);
    assert_eq!(quads.indices, [0, 3, 1, 0, 2, 3]);
    // Of its own red, at the throb's quarter: linear red at its high; the first, hidden, none.
    let frame = DecalFrame {
        elapsed_s: 0.5,
        ..frame
    };
    decals.lay(&[shown(0, None), shown(1, at)], frame);
    assert_eq!(decals.groups[0].quads.colors, [[1.0, 0.0, 0.0, 1.0]; 4]);
    // None shown lays none.
    decals.lay(&[shown(0, None)], frame);
    assert_eq!(decals.groups[0].quads.positions, [[0.0; 3]; 0]);
}

#[test]
fn an_attack_s_decal_lies_about_the_ground_it_attacks_alone() {
    // A target of the ground at (3, 1, 4) on a map of no heights lies there; a unit's, or none,
    // shows none.
    let point = SimVec3::new(Num::int(3), Num::int(1), Num::int(4));
    assert_eq!(
        ShownDecal::attacked(Some(AttackAim::Ground(point)), None),
        Some(Vec3::new(3.0, 1.0, 4.0))
    );
    let unit = IdAllocator::default().allocate();
    assert_eq!(
        ShownDecal::attacked(Some(AttackAim::Enemy(unit)), None),
        None
    );
    assert_eq!(
        ShownDecal::attacked(Some(AttackAim::Forced(unit)), None),
        None
    );
    assert_eq!(ShownDecal::attacked(None, None), None);
}
