use std::hint::black_box;

use bevy::math::{Affine3A, Vec3};
use campfire_client_files::Spread;
use campfire_measure::{Kind, Scale};
use criterion::Criterion;

use crate::view::effects::particle_run::ParticleRun;
use crate::view::effects::particle_run::internals::{book, name, system};

/// The cap of Zero Hour's particles, and the particles a step emits at it.
const CAP: u32 = 2_500;
const EMITTED: usize = 500;

/// One step of a run held at its cap of `CAP` particles by five systems of the ranks 0 to 4,
/// each emitting a fifth of `EMITTED` particles a step that live 100: each particle of a rank
/// above the lowest alive removes the oldest below it, and each of the lowest is not made.
pub(crate) fn step(c: &mut Criterion) {
    let mut group = Kind::Atomic.group(c, "particle_run", Scale::Sample);
    group.throughput(campfire_measure::elements(EMITTED));
    let names = ["rank0", "rank1", "rank2", "rank3", "rank4"];
    #[expect(clippy::cast_precision_loss, reason = "a burst of a hundred particles")]
    let burst = Spread::of((EMITTED / names.len()) as f32);
    let systems = (0..).zip(names).map(|(rank, text)| {
        let ranked = campfire_client_files::ParticleSystem {
            rank: Some(rank),
            burst_count: burst,
            ..system()
        };
        (text, ranked)
    });
    let book = book(CAP, systems);
    let mut run = ParticleRun::new(1);
    for text in names {
        let id = book.id(&name(text)).expect("a system of the book");
        run.start(&book, id, Affine3A::from_translation(Vec3::ZERO));
    }
    let level = |_: f32, _: f32| 0.0;
    // Past the cap after five steps, and at its steady mix of ranks well before 200.
    for _ in 0..200 {
        run.step(&book, level);
    }
    group.bench_function("step", |b| {
        b.iter(|| {
            run.step(&book, level);
            black_box(&run);
        });
    });
}
