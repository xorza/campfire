//! The soak's command, which `campfire_soak::run` runs with the allocator it counts the heap by.

use std::process::ExitCode;

use campfire_vitals::CountingAllocator;

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator::new();

fn main() -> ExitCode {
    campfire_soak::run(&ALLOCATOR)
}
