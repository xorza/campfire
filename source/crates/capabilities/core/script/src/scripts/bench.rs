use std::hint::black_box;
use std::num::{NonZeroU32, NonZeroU64};

use campfire_common::PlayerSlot;
use campfire_measure::{Kind, Scale};
use campfire_sim::{MatchRate, StableId};
use campfire_visibility::Visibility;
use criterion::Criterion;
use rhai::INT;

use crate::script_host::budget::Budget;
use crate::scripts::ctx::Ctx;
use crate::scripts::view::View;
use crate::scripts::view::unit::Unit;

/// The calls of a case: one for each unit of a kernel's scene, as a tick of 1,000 AIs makes.
const CALLS: usize = 1000;
/// The 3v3's limit per call.
const PER_CALL: NonZeroU64 = NonZeroU64::new(20_000).unwrap();

/// What each hook call of a match pays before its script runs, `CALLS` times over, on the host a
/// match runs, which its ctx makes and tags (02-engine-core.md, A match's host is made by its
/// ctx): an empty hook given the `ctx` and a number, `call`, and the same given a unit's handle,
/// `handle`. `script_host`'s cases of those names are these on a host with no tag, given a number
/// for the `ctx`.
pub(crate) fn ctx(c: &mut Criterion) {
    let view = View::new(
        MatchRate::new(NonZeroU32::new(30).unwrap()),
        Visibility::DEFAULT,
        |_| {},
    );
    let ctx = Ctx::new(view.clone());
    let mut host = ctx.host(PER_CALL);
    let script = host
        .compile("fn empty(ctx, unit) {}")
        .expect("the bench's script compiles");
    let mut budget = Budget::new(u64::MAX);
    let id = StableId::of_player(PlayerSlot::new(0));

    let mut group = Kind::Atomic.group(c, "script_ctx", Scale::Sample);
    group.throughput(campfire_measure::elements(CALLS));
    group.bench_function("call", |b| {
        b.iter(|| {
            for unit in 0..CALLS {
                let unit = INT::try_from(unit).expect("a call's index fits");
                let called = host
                    .call(&mut budget, script, "empty", (ctx.clone(), unit))
                    .expect("the bench's hook runs");
                black_box(&called);
            }
        });
    });
    group.bench_function("handle", |b| {
        b.iter(|| {
            for row in 0..CALLS {
                let unit = Unit::new(id, row, view.clone());
                let called = host
                    .call(&mut budget, script, "empty", (ctx.clone(), unit))
                    .expect("the bench's hook runs");
                black_box(&called);
            }
        });
    });
    group.finish();
}
