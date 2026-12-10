use std::collections::BTreeMap;
use std::f32::consts::FRAC_PI_2;

use bevy::math::Affine3A;
use campfire_client_files::{
    AlphaKey, ColorKey, EffectsFields, EffectsFile, EmissionVelocity, EmissionVolume,
    ParticleSystem, Spread,
};
use campfire_common::DeclaredName;
use campfire_values::PackagePath;

use super::*;

fn name(text: &str) -> DeclaredName {
    DeclaredName::new(text).unwrap()
}

/// A system of one particle at rest, of `size`, turned `angle`, red at an alpha of half, of the
/// texture `texture`, drawn in `blend`, lying on the ground when `ground_aligned`.
fn system(
    texture: &str,
    blend: Blend,
    size: f32,
    angle: f32,
    ground_aligned: bool,
) -> ParticleSystem {
    ParticleSystem {
        rank: None,
        blend,
        texture: PackagePath::parse(texture).unwrap(),
        ground_aligned,
        up_towards_emitter: false,
        above_ground_only: false,
        angle: Spread::of(angle),
        angular_rate: Spread::ZERO,
        angular_damping: Spread::of(1.0),
        velocity_damping: Spread::of(1.0),
        gravity: 0.0,
        drift: Vec3::ZERO,
        lifetime: Spread::of(10.0),
        system_lifetime: 1,
        size: Spread::of(size),
        start_size_rate: Spread::ZERO,
        size_rate: Spread::ZERO,
        size_rate_damping: Spread::of(1.0),
        alpha: vec![AlphaKey {
            alpha: Spread::of(0.5),
            at: 0,
        }],
        color: vec![ColorKey {
            color: [1.0, 0.0, 0.0],
            at: 0,
        }],
        color_scale: Spread::ZERO,
        burst_delay: Spread::ZERO,
        burst_count: Spread::of(1.0),
        initial_delay: Spread::ZERO,
        velocity: EmissionVelocity::Still,
        volume: EmissionVolume::Point,
        hollow: false,
        slave: None,
        attached: None,
    }
}

#[test]
fn each_group_s_quads_face_the_view_or_lie_on_the_ground_turned_and_tinted() {
    // A smoke of size 1 facing the view at the origin, mixed by its alpha; a scorch of size 2
    // turned a right angle on the ground at (10, 0, 0), of an alpha test.
    let systems = BTreeMap::from([
        (
            name("smoke"),
            system("client/textures/smoke.ktx2", Blend::Alpha, 1.0, 0.0, false),
        ),
        (
            name("scorch"),
            system(
                "client/textures/scorch.ktx2",
                Blend::Mask { cutoff: 0.5 },
                2.0,
                FRAC_PI_2,
                true,
            ),
        ),
    ]);
    let fields = EffectsFields {
        systems,
        ..EffectsFields::new(1.0 / 30.0, 10)
    };
    let book = EffectBook::new(&EffectsFile::new(fields).unwrap());
    let mut run = ParticleRun::new(1);
    for (text, at) in [("smoke", Vec3::ZERO), ("scorch", Vec3::new(10.0, 0.0, 0.0))] {
        run.start(
            &book,
            book.id(&name(text)).unwrap(),
            Affine3A::from_translation(at),
        );
    }
    run.step(&book, |_, _| 0.0);
    let mut quads = ParticleQuads::default();
    let view = ViewAxes {
        right: Vec3::X,
        up: Vec3::Y,
    };
    quads.build(&book, &run, view, 1.0);
    // The groups by their systems' names: the scorch's first.
    let [scorch, smoke] = [GroupId::of(0), GroupId::of(1)].map(|id| quads.group_mut(id).clone());
    // The smoke's corners half a unit about it in the view's plane, from its top left
    // counter-clockwise, red at half its alpha, its sRGB shares 1 and 0 the same in linear.
    assert_eq!(
        smoke.positions,
        [
            [-0.5, 0.5, 0.0],
            [-0.5, -0.5, 0.0],
            [0.5, -0.5, 0.0],
            [0.5, 0.5, 0.0]
        ]
    );
    assert_eq!(smoke.uvs, [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]]);
    assert_eq!(smoke.colors, [[1.0, 0.0, 0.0, 0.5]; 4]);
    assert_eq!(smoke.indices, [0, 1, 2, 0, 2, 3]);
    // The scorch's corners a unit about it on the ground, turned a right angle: its top left,
    // (−0.5, 0.5), turns to (−0.5, −0.5), along the ground's `x` and `y`, the engine's `x` and
    // `−z`, so (10 − 1, 0, 1). An alpha test draws its texture untinted.
    let expected = [
        [9.0, 0.0, 1.0],
        [11.0, 0.0, 1.0],
        [11.0, 0.0, -1.0],
        [9.0, 0.0, -1.0],
    ];
    for (corner, expected) in scorch.positions.iter().zip(expected) {
        assert!(
            Vec3::from(*corner).abs_diff_eq(Vec3::from(expected), 1e-6),
            "{corner:?}"
        );
    }
    assert_eq!(scorch.colors, [[1.0; 4]; 4]);
    assert_eq!(scorch.indices, [0, 1, 2, 0, 2, 3]);
}

#[test]
fn a_particle_is_drawn_between_its_place_before_its_last_step_and_its_place() {
    // A particle of size 1 that drifts 4 along `x` a step, from the origin: the step it is made
    // in moves it to 4, where it is drawn at any fraction, as it stood nowhere before; its next
    // step moves it from 4 to 8.
    let drifting = ParticleSystem {
        drift: Vec3::new(4.0, 0.0, 0.0),
        ..system("client/textures/smoke.ktx2", Blend::Alpha, 1.0, 0.0, false)
    };
    let fields = EffectsFields {
        systems: BTreeMap::from([(name("smoke"), drifting)]),
        ..EffectsFields::new(1.0 / 30.0, 10)
    };
    let book = EffectBook::new(&EffectsFile::new(fields).unwrap());
    let mut run = ParticleRun::new(1);
    let smoke = book.id(&name("smoke")).unwrap();
    run.start(&book, smoke, Affine3A::from_translation(Vec3::ZERO));
    let view = ViewAxes {
        right: Vec3::X,
        up: Vec3::Y,
    };
    let mut quads = ParticleQuads::default();
    // Where the quad's top left corner, half a unit left of and above its particle, is drawn.
    let mut drawn_at = |run: &ParticleRun, fraction: f32| {
        quads.build(&book, run, view, fraction);
        let [x, y, z] = quads.group_mut(GroupId::of(0)).positions[0];
        Vec3::new(x + 0.5, y - 0.5, z)
    };
    run.step(&book, |_, _| 0.0);
    for fraction in [0.0, 0.25, 1.0] {
        assert_eq!(drawn_at(&run, fraction), Vec3::new(4.0, 0.0, 0.0));
    }
    // 4 + (8 − 4) × 0.25 = 5.
    run.step(&book, |_, _| 0.0);
    assert_eq!(drawn_at(&run, 0.0), Vec3::new(4.0, 0.0, 0.0));
    assert_eq!(drawn_at(&run, 0.25), Vec3::new(5.0, 0.0, 0.0));
    assert_eq!(drawn_at(&run, 1.0), Vec3::new(8.0, 0.0, 0.0));
}
