use campfire_harness::bench;
use campfire_vitals::CountingAllocator;
use criterion::{criterion_group, criterion_main};

/// The shipped binaries' allocator, so the server's tick is timed as a server runs it
/// (02-engine-core.md, A counting allocator ships).
#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator::new();

criterion_group!(benches, bench::run);
criterion_main!(benches);
