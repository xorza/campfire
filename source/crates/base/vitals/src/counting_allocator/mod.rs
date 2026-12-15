#![expect(
    unsafe_code,
    reason = "`GlobalAlloc` is an unsafe trait (02-engine-core.md, Unsafe only where an outside API asks)"
)]
#![expect(
    clippy::disallowed_types,
    reason = "a global allocator gets no state of its caller, so a thread's shard is its own"
)]

use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

/// The shards a thread owns alone, one each of the first threads that allocate.
const OWNED: usize = 64;

/// The shard every other thread shares: one past the owned.
const SHARED: usize = OWNED;

/// A thread's shard before it takes one.
const UNSET: usize = usize::MAX;

thread_local! {
    /// The thread's shard, taken at its first allocation: a constant initializer, so the
    /// allocator never allocates to read it.
    static SHARD: Cell<usize> = const { Cell::new(UNSET) };
}

/// The system's allocator, counting each allocation and free of the process and their bytes, the
/// global allocator of every shipped binary (02-engine-core.md, A counting allocator ships). A
/// reallocation counts as an allocation of its new size and a free of its old. Each of the first
/// 64 threads that allocate owns a shard of relaxed atomics alone on its cache lines, which it
/// writes by a load and a store, as no other thread writes it; every later thread, and a thread
/// whose locals are gone, adds to one shared shard. A read sums them.
#[derive(Debug)]
pub struct CountingAllocator {
    shards: [Shard; OWNED + 1],
    next_shard: AtomicUsize,
}

/// One shard's counts, alone on its lines: 128 bytes, as a line's neighbour is prefetched with it
/// on x86-64, and as Apple's cores' lines are, crossbeam's `CachePadded`.
#[derive(Debug)]
#[repr(align(128))]
struct Shard {
    allocations: AtomicU64,
    frees: AtomicU64,
    bytes_allocated: AtomicU64,
    bytes_freed: AtomicU64,
}

/// What a counting allocator counted since the process started, summed over its shards.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct AllocatorCounts {
    pub allocations: u64,
    pub frees: u64,
    pub bytes_allocated: u64,
    pub bytes_freed: u64,
}

impl CountingAllocator {
    pub const fn new() -> Self {
        Self {
            shards: [const { Shard::new() }; OWNED + 1],
            next_shard: AtomicUsize::new(0),
        }
    }

    /// The counts of every thread so far. Each total only grows from one read to the next; an
    /// allocation and its free on other threads, as a read passes their shards, may be read in
    /// either order.
    pub fn counts(&self) -> AllocatorCounts {
        let mut counts = AllocatorCounts::default();
        for shard in &self.shards {
            counts.allocations += shard.allocations.load(Ordering::Relaxed);
            counts.frees += shard.frees.load(Ordering::Relaxed);
            counts.bytes_allocated += shard.bytes_allocated.load(Ordering::Relaxed);
            counts.bytes_freed += shard.bytes_freed.load(Ordering::Relaxed);
        }
        counts
    }

    #[inline]
    fn count(&self, allocated: Option<usize>, freed: Option<usize>) {
        let index = SHARD
            .try_with(|shard| {
                if shard.get() == UNSET {
                    let taken = self.next_shard.fetch_add(1, Ordering::Relaxed);
                    shard.set(taken.min(SHARED));
                }
                shard.get()
            })
            .unwrap_or(SHARED);
        let shard = &self.shards[index];
        if index == SHARED {
            shard.count::<true>(allocated, freed);
        } else {
            shard.count::<false>(allocated, freed);
        }
    }
}

impl Default for CountingAllocator {
    fn default() -> Self {
        Self::new()
    }
}

impl Shard {
    const fn new() -> Self {
        Self {
            allocations: AtomicU64::new(0),
            frees: AtomicU64::new(0),
            bytes_allocated: AtomicU64::new(0),
            bytes_freed: AtomicU64::new(0),
        }
    }

    /// Counts an allocation and a free of the sizes given into the shard: by a locked add when
    /// threads share it, else by a load and a store, as only its thread writes it.
    #[inline]
    fn count<const SHARED_BY_THREADS: bool>(&self, allocated: Option<usize>, freed: Option<usize>) {
        let add = |count: &AtomicU64, amount: u64| {
            if SHARED_BY_THREADS {
                count.fetch_add(amount, Ordering::Relaxed);
            } else {
                count.store(count.load(Ordering::Relaxed) + amount, Ordering::Relaxed);
            }
        };
        if let Some(size) = freed {
            add(&self.frees, 1);
            add(&self.bytes_freed, size as u64);
        }
        if let Some(size) = allocated {
            add(&self.allocations, 1);
            add(&self.bytes_allocated, size as u64);
        }
    }
}

impl AllocatorCounts {
    /// The bytes allocated and not freed, none below zero, as a read may see a free before the
    /// allocation it frees.
    pub const fn live_bytes(&self) -> u64 {
        self.bytes_allocated.saturating_sub(self.bytes_freed)
    }
}

// SAFETY: each call is `System`'s, whose contract is the caller's; the counts touch no memory the
// call returns.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller's contract for `alloc` is `System.alloc`'s.
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            self.count(Some(layout.size()), None);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        self.count(None, Some(layout.size()));
        // SAFETY: `ptr` came from `System` with `layout`, as every allocation here does.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller's contract for `alloc_zeroed` is `System.alloc_zeroed`'s.
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            self.count(Some(layout.size()), None);
        }
        ptr
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: `ptr` came from `System` with `layout`, and the caller's contract for `realloc`
        // is `System.realloc`'s.
        let moved = unsafe { System.realloc(ptr, layout, new_size) };
        if !moved.is_null() {
            self.count(Some(new_size), Some(layout.size()));
        }
        moved
    }
}

#[cfg(test)]
mod tests;
