# Bench builds

What the build of every bench takes of the machine's memory, measured 2026-12-11 on master after `0ce4e0ae8`, as the bench profile builds them: the release profile's fat LTO at one codegen unit, `debug = "line-tables-only"`.

## Method

- **Machine:** Intel Core i9-13980HX, 32 threads, 64 GB of RAM, Linux, a laptop on mains power, no other work.
- **Build:** `cargo benches --list`, then an alias of `cargo bench` over the 19 crates with a `[[bench]]`, at 4 jobs (`CARGO_BUILD_JOBS=4`), from a bench profile of no unit built.
- **A peak:** each `rustc` process's `VmHWM` from `/proc`, sampled every 250 ms, by its `--crate-name`, and the least `MemAvailable` of the run; a floor of 6 GiB available would have stopped the build.

## Results

- **The run:** 1,090 s; it ended whole, at least 15.4 GiB available at its lowest.
- **The largest units:** the client's library, `campfire_client`, 19.34 GiB; the bench links of `net-harness` 15.81, `client` 10.54, `net-interpolation` 8.31, `net-replication` 8.14, `net-messages` 7.27, `zero-hour-check` 6.56, `allocations` 6.36, `harness` 6.16 and `capabilities` 5.89 GiB; the zero hour check's library 6.58 and the net crate's 4.22; every other unit under 4 GiB.
- **Before:** at the default of a job for each core, the same build took all 64 GB and 10 GB of swap before it ended (a run of 2026-12-10).
