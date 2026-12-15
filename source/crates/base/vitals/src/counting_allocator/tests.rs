use campfire_threads::internals::Race;

use super::*;

#[test]
fn each_allocation_free_and_reallocation_counts_with_its_bytes() {
    let allocator = CountingAllocator::new();
    let wide = Layout::from_size_align(64, 8).unwrap();
    let narrow = Layout::from_size_align(32, 8).unwrap();
    // SAFETY: each pointer is freed once, with the layout it has, by the allocator that gave it.
    unsafe {
        let first = allocator.alloc(wide);
        let second = allocator.alloc_zeroed(narrow);
        let grown = allocator.realloc(second, narrow, 100);
        // Three allocations of 64, 32 and 100 bytes, and the free of the 32 the reallocation
        // moved from.
        assert_eq!(
            allocator.counts(),
            AllocatorCounts {
                allocations: 3,
                frees: 1,
                bytes_allocated: 196,
                bytes_freed: 32
            }
        );
        assert_eq!(allocator.counts().live_bytes(), 164);
        allocator.dealloc(first, wide);
        allocator.dealloc(grown, Layout::from_size_align(100, 8).unwrap());
    }
    let counts = allocator.counts();
    assert_eq!((counts.allocations, counts.frees), (3, 3));
    assert_eq!(counts.live_bytes(), 0);
}

#[test]
fn each_of_the_first_threads_owns_a_shard_and_the_rest_share_one() {
    let allocator = CountingAllocator::new();
    let layout = Layout::from_size_align(16, 8).unwrap();
    Race::run(OWNED + 2, |_| {
        // SAFETY: the pointer is freed once, with its layout, by the allocator that gave it.
        unsafe { allocator.dealloc(allocator.alloc(layout), layout) };
    });
    // 66 threads: 64 owned a shard each, and the last two shared the 65th.
    let taken: Vec<u64> = allocator
        .shards
        .iter()
        .map(|shard| shard.allocations.load(Ordering::Relaxed))
        .collect();
    assert_eq!(taken[..OWNED], [1; OWNED]);
    assert_eq!(taken[SHARED], 2);
    assert_eq!(allocator.counts().allocations, 66);
    assert_eq!(allocator.counts().bytes_allocated, 66 * 16);
    assert_eq!(allocator.counts().live_bytes(), 0);
}

#[test]
fn a_shard_is_alone_on_its_lines() {
    assert_eq!(size_of::<Shard>(), 128);
    assert_eq!(align_of::<Shard>(), 128);
}
