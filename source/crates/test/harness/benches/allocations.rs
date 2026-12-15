use campfire_harness::bench::run_allocations;
use campfire_measure::{Allocations, AuditAllocator};
use criterion::{Criterion, criterion_group, criterion_main};

#[global_allocator]
static ALLOCATOR: AuditAllocator = AuditAllocator::new();

fn counted() -> Criterion<Allocations> {
    Criterion::default().with_measurement(Allocations::new(&ALLOCATOR))
}

criterion_group! {
    name = benches;
    config = counted();
    targets = run_allocations
}
criterion_main!(benches);
