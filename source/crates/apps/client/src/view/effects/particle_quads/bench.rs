use std::hint::black_box;
use std::num::NonZeroU8;

use bevy::math::{Affine3A, Vec3};
use campfire_client_files::{
    Blend, ParticleDraw, ParticleFacing, ParticleShape, ParticleSystem, Spread,
};
use campfire_measure::{Kind, Scale};
use campfire_values::PackagePath;
use criterion::Criterion;

use crate::view::effects::particle_quads::{ParticleQuads, ParticleView, ViewAxes};
use crate::view::effects::particle_run::ParticleRun;
use crate::view::effects::particle_run::internals::{book, name, system};

/// The particles of Zero Hour's cap, and the draw groups they lie in.
const PARTICLES: usize = 2_500;
const GROUPS: usize = 8;

/// One frame's quads of `PARTICLES` particles in `GROUPS` draw groups of a texture each, every
/// other group's lying on the ground and the rest facing the camera, each particle drawn half
/// way through its step.
pub(crate) fn build(c: &mut Criterion) {
    let mut group = Kind::Atomic.group(c, "particle_quads", Scale::Sample);
    group.throughput(campfire_measure::elements(PARTICLES));
    let names = ["a", "b", "c", "d", "e", "f", "g", "h"];
    assert_eq!(names.len(), GROUPS);
    #[expect(
        clippy::cast_precision_loss,
        reason = "a burst of a few hundred particles"
    )]
    let burst = Spread::of((PARTICLES / GROUPS) as f32);
    let systems = names.iter().enumerate().map(|(at, &text)| {
        let texture = format!("client/textures/{text}.ktx2");
        let shape = ParticleShape::Square {
            facing: if at % 2 == 0 {
                ParticleFacing::Ground
            } else {
                ParticleFacing::Camera
            },
            layers: NonZeroU8::MIN,
        };
        let drawn = ParticleSystem {
            rank: None,
            draw: ParticleDraw::Painted {
                texture: PackagePath::parse(&texture).expect("a texture's path"),
                blend: Blend::Alpha,
                shape,
            },
            burst_count: burst,
            system_lifetime: 1,
            ..system()
        };
        (text, drawn)
    });
    let book = book(0, systems);
    let mut run = ParticleRun::new(1);
    for text in names {
        let id = book.id(&name(text)).expect("a system of the book");
        run.start(&book, id, Affine3A::from_translation(Vec3::ZERO));
    }
    run.step(&book, |_, _| 0.0);
    let view = ParticleView {
        axes: ViewAxes {
            right: Vec3::X,
            up: Vec3::Y,
        },
        eye: Vec3::new(0.0, 0.0, 100.0),
        fraction: 0.5,
    };
    let mut quads = ParticleQuads::default();
    group.bench_function("build", |b| {
        b.iter(|| {
            quads.build(&book, &run, black_box(view));
            black_box(&quads);
        });
    });
}
