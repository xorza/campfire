use std::collections::BTreeMap;
use std::f32::consts::FRAC_PI_2;

use bevy::math::Affine3A;
use campfire_client_files::{
    AlphaKey, ColorKey, EffectsFields, EffectsFile, EmissionVelocity, EmissionVolume, ParticleDraw,
    ParticleSystem, Spread,
};
use campfire_common::DeclaredName;
use campfire_values::PackagePath;

use super::*;

fn name(text: &str) -> DeclaredName {
    DeclaredName::new(text).unwrap()
}

/// The draw of the texture `texture` in `blend`, in `shape`.
fn painted(texture: &str, blend: Blend, shape: ParticleShape) -> ParticleDraw {
    ParticleDraw::Painted {
        texture: PackagePath::parse(texture).unwrap(),
        blend,
        shape,
    }
}

/// A system of one particle at rest, of `size`, turned `angle`, red at an alpha of half, drawn
/// as `draw` says.
fn system(draw: ParticleDraw, size: f32, angle: f32) -> ParticleSystem {
    ParticleSystem {
        rank: None,
        draw,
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
        wind: None,
        slave: None,
        attached: None,
    }
}

/// A view along `−z` from 10 out on `z`, drawn at the end of its step.
const VIEW: ParticleView = ParticleView {
    axes: ViewAxes {
        right: Vec3::X,
        up: Vec3::Y,
    },
    eye: Vec3::new(0.0, 0.0, 10.0),
    fraction: 1.0,
};

/// A square facing the camera in `count` layers.
fn layers(count: u8) -> ParticleShape {
    ParticleShape::Square {
        facing: ParticleFacing::Camera,
        layers: NonZeroU8::new(count).unwrap(),
    }
}

#[test]
fn each_group_s_quads_face_the_view_or_lie_on_the_ground_turned_and_tinted() {
    // A smoke of size 1 facing the view at the origin in 3 layers, mixed by its alpha; a scorch
    // of size 2 turned a right angle on the ground at (10, 0, 0) in 2 layers, of an alpha test.
    let systems = BTreeMap::from([
        (
            name("smoke"),
            system(
                painted("client/textures/smoke.ktx2", Blend::Alpha, layers(3)),
                1.0,
                0.0,
            ),
        ),
        (
            name("scorch"),
            system(
                painted(
                    "client/textures/scorch.ktx2",
                    Blend::Mask { cutoff: 0.5 },
                    ParticleShape::Square {
                        facing: ParticleFacing::Ground,
                        layers: NonZeroU8::new(2).unwrap(),
                    },
                ),
                2.0,
                FRAC_PI_2,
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
    quads.build(&book, &run, VIEW);
    // The groups by their systems' names: the scorch's first.
    let [scorch, smoke] = [GroupId::of(0), GroupId::of(1)].map(|id| quads.group_mut(id).clone());
    // The smoke's corners half a unit about it in the view's plane, from its top left
    // counter-clockwise, red at half its alpha, its sRGB shares 1 and 0 the same in linear; each
    // of its layers 1 × 0.1 / 3 nearer the eye, along `z`, than the one before.
    let corners = [[-0.5, 0.5], [-0.5, -0.5], [0.5, -0.5], [0.5, 0.5]];
    let expected = [0.0, 1.0 / 30.0, 2.0 / 30.0]
        .into_iter()
        .flat_map(|z| corners.map(|[x, y]| Vec3::new(x, y, z)));
    assert_eq!(smoke.positions.len(), 12);
    for (corner, expected) in smoke.positions.iter().zip(expected) {
        let corner = Vec3::from(*corner);
        assert!(corner.abs_diff_eq(expected, 1e-6), "{corner} {expected}");
    }
    assert_eq!(
        smoke.uvs,
        [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]].repeat(3)
    );
    assert_eq!(smoke.colors, [[1.0, 0.0, 0.0, 0.5]; 12]);
    let indices = [0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7, 8, 9, 10, 8, 10, 11];
    assert_eq!(smoke.indices, indices);
    // The scorch's corners a unit about it on the ground, turned a right angle: its top left,
    // (−0.5, 0.5), turns to (−0.5, −0.5), along the ground's `x` and `y`, the engine's `x` and
    // `−z`, so (10 − 1, 0, 1); its second layer lies where its first does, as a square on the
    // ground moves none. An alpha test draws its texture untinted.
    let expected = [
        [9.0, 0.0, 1.0],
        [11.0, 0.0, 1.0],
        [11.0, 0.0, -1.0],
        [9.0, 0.0, -1.0],
    ]
    .repeat(2);
    assert_eq!(scorch.positions.len(), 8);
    for (corner, expected) in scorch.positions.iter().zip(expected) {
        assert!(
            Vec3::from(*corner).abs_diff_eq(Vec3::from(expected), 1e-6),
            "{corner:?}"
        );
    }
    assert_eq!(scorch.colors, [[1.0; 4]; 8]);
    assert_eq!(scorch.indices, [0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7]);
}

#[test]
fn a_streak_s_particles_draw_one_strip_from_the_oldest_and_a_lone_one_a_square() {
    // A streak of a particle a step from the origin, each of size 1 growing 1 a step and
    // drifting 4 along `x` a step, red at half its alpha, its lone particle lying on the
    // ground. Its first step makes one, at 4 and of size 2, which draws a square on the ground,
    // 2 wide, its top left at the game's `y` of 1, the engine's `z` of −1.
    let streak = ParticleSystem {
        drift: Vec3::new(4.0, 0.0, 0.0),
        size_rate: Spread::of(1.0),
        system_lifetime: 0,
        ..system(
            painted(
                "client/textures/streak.ktx2",
                Blend::Add,
                ParticleShape::Streak {
                    facing: ParticleFacing::Ground,
                },
            ),
            1.0,
            0.0,
        )
    };
    let fields = EffectsFields {
        systems: BTreeMap::from([(name("streak"), streak)]),
        ..EffectsFields::new(1.0 / 30.0, 10)
    };
    let book = EffectBook::new(&EffectsFile::new(fields).unwrap());
    let mut run = ParticleRun::new(1);
    let id = book.id(&name("streak")).unwrap();
    run.start(&book, id, Affine3A::from_translation(Vec3::ZERO));
    let mut quads = ParticleQuads::default();
    run.step(&book, |_, _| 0.0);
    quads.build(&book, &run, VIEW);
    let lone = quads.group_mut(GroupId::of(0)).clone();
    let square = [
        [3.0, 0.0, -1.0],
        [3.0, 0.0, 1.0],
        [5.0, 0.0, 1.0],
        [5.0, 0.0, -1.0],
    ];
    assert_eq!(lone.positions, square);
    assert_eq!(lone.indices, [0, 1, 2, 0, 2, 3]);
    // Three steps on, its four particles stand at 16, 12, 8 and 4, of sizes 5, 4, 3 and 2, the
    // oldest first, which the strip joins. Seen from above the origin, each crossing runs along
    // `y`, its left below, half as wide as the particle its segment ends at, the oldest's as the
    // next one's: 4, 4, 3 and 2. Its `v` is 0 at either end, and between them the parity of
    // the next particle's ordinal, 2 and 3.
    for _ in 0..3 {
        run.step(&book, |_, _| 0.0);
    }
    quads.build(&book, &run, VIEW);
    let strip = quads.group_mut(GroupId::of(0)).clone();
    let crossings = [[16.0, 4.0], [12.0, 4.0], [8.0, 3.0], [4.0, 2.0]];
    let positions = crossings.map(|[x, half]| [[x, -half, 0.0], [x, half, 0.0]]);
    assert_eq!(strip.positions, positions.concat());
    let vs = [0.0, 0.0, 1.0, 0.0];
    assert_eq!(strip.uvs, vs.map(|v| [[0.0, v], [1.0, v]]).concat());
    assert_eq!(strip.colors, [[1.0, 0.0, 0.0, 0.5]; 8]);
    let joins = [0, 1, 2, 2, 1, 3, 2, 3, 4, 4, 3, 5, 4, 5, 6, 6, 5, 7];
    assert_eq!(strip.indices, joins);
}

#[test]
fn a_particle_is_drawn_between_its_place_before_its_last_step_and_its_place() {
    // A particle of size 1 that drifts 4 along `x` a step, from the origin: the step it is made
    // in moves it to 4, where it is drawn at any fraction, as it stood nowhere before; its next
    // step moves it from 4 to 8.
    let drifting = ParticleSystem {
        drift: Vec3::new(4.0, 0.0, 0.0),
        ..system(
            painted(
                "client/textures/smoke.ktx2",
                Blend::Alpha,
                ParticleShape::FACING,
            ),
            1.0,
            0.0,
        )
    };
    let fields = EffectsFields {
        systems: BTreeMap::from([(name("smoke"), drifting)]),
        ..EffectsFields::new(1.0 / 30.0, 10)
    };
    let book = EffectBook::new(&EffectsFile::new(fields).unwrap());
    let mut run = ParticleRun::new(1);
    let smoke = book.id(&name("smoke")).unwrap();
    run.start(&book, smoke, Affine3A::from_translation(Vec3::ZERO));
    let mut quads = ParticleQuads::default();
    // Where the quad's top left corner, half a unit left of and above its particle, is drawn.
    let mut drawn_at = |run: &ParticleRun, fraction: f32| {
        quads.build(&book, run, ParticleView { fraction, ..VIEW });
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

#[test]
fn a_smudge_draws_a_square_facing_the_view_each_vertex_of_its_jitter_drawn_anew_each_step() {
    // A smudge of size 2 turned a right angle at the origin, red at half its alpha, its middle
    // moved by up to a quarter of its side; and a smoke beside it, of a texture.
    let systems = BTreeMap::from([
        (
            name("smoke"),
            system(
                painted("client/textures/smoke.ktx2", Blend::Alpha, layers(1)),
                1.0,
                0.0,
            ),
        ),
        (
            name("smudge"),
            system(ParticleDraw::Smudge { jitter: 0.25 }, 2.0, FRAC_PI_2),
        ),
    ]);
    let fields = EffectsFields {
        systems,
        ..EffectsFields::new(1.0 / 30.0, 10)
    };
    let book = EffectBook::new(&EffectsFile::new(fields).unwrap());
    let mut run = ParticleRun::new(1);
    for text in ["smoke", "smudge"] {
        let id = book.id(&name(text)).unwrap();
        run.start(&book, id, Affine3A::IDENTITY);
    }
    let mut quads = ParticleQuads::default();
    let mut jitters = Vec::new();
    for _ in 0..2 {
        run.step(&book, |_, _| 0.0);
        quads.build(&book, &run, VIEW);
        let smudge = quads.group_mut(GroupId::of(1)).clone();
        // Its corners a unit about it in the view's plane, turned a right angle: its top left,
        // (−1, 1), turns to (−1, −1); tinted by its color, its sRGB the same in linear.
        let expected = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
        for (corner, [x, y]) in smudge.positions.iter().zip(expected) {
            let corner = Vec3::from(*corner);
            assert!(corner.abs_diff_eq(Vec3::new(x, y, 0.0), 1e-6), "{corner}");
        }
        assert_eq!(smudge.uvs, [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]]);
        assert_eq!(smudge.colors, [[1.0, 0.0, 0.0, 0.5]; 4]);
        assert_eq!(smudge.indices, [0, 1, 2, 0, 2, 3]);
        // Each vertex carries its particle's jitter, within a quarter of its side along each.
        let particle = run
            .particles()
            .find(|particle| particle.form == ParticleForm::Smudge);
        let jitter = particle.unwrap().jitter.to_array();
        assert_eq!(smudge.jitters, [jitter; 4]);
        assert!(jitter.iter().all(|share| share.abs() <= 0.25), "{jitter:?}");
        jitters.push(jitter);
        // The smoke's quads hold none.
        assert!(quads.group_mut(GroupId::of(0)).jitters.is_empty());
    }
    // Its second step draws it anew.
    assert_ne!(jitters[0], jitters[1]);
}
