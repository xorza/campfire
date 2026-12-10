//! `atomic/link_model_run/admit_…`: one packet through [`LinkModelRun::admit`] under each kind of
//! model.
use core::time::Duration;
use std::hint::black_box;

use campfire_math::Num;
use campfire_measure::{Kind, Scale};
use campfire_net_core::Instant;
use criterion::Criterion;

use crate::link_model::LinkModel;
use crate::link_model_run::LinkModelRun;
use crate::probability::Probability;
use crate::rate_limit::RateLimit;
use crate::stream_seed::StreamSeed;

/// A 1200 B packet each millisecond, which the 2 MB/s rate limit drains in 0.6 ms, so its queue
/// stays empty.
const INTERVAL: Duration = Duration::from_millis(1);
const BYTES: usize = 1200;

pub(crate) fn atomic(criterion: &mut Criterion) {
    let models = [
        ("perfect", LinkModel::perfect()),
        (
            "jitter_and_burst_loss",
            LinkModel::default()
                .with_latency(Duration::from_millis(40))
                .with_jitter(Duration::from_millis(8))
                .with_simple_gilbert_loss(Probability::per_mille(5), Num::int(8)),
        ),
        (
            "rate_limited",
            LinkModel::perfect().with_rate(RateLimit::new(2_000_000, 64_000)),
        ),
    ];
    let mut group = Kind::Atomic.group(criterion, "link_model_run", Scale::Sample);
    for (name, model) in models {
        group.bench_function(format!("admit_{name}"), |bencher| {
            let mut run = LinkModelRun::new(StreamSeed::new(0));
            let mut now = Instant::ZERO;
            bencher.iter(|| {
                now += INTERVAL;
                black_box(run.admit(&model, BYTES, now))
            });
        });
    }
    group.finish();
}
