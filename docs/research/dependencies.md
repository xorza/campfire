# Dependencies

What the workspace's build holds, counted on 10 December 2026 with `cargo tree --workspace -e normal,build,dev --prune <crate>` over every member, dev builds included: the packages a crate alone brings, a floor, as a dropped crate may also turn off features it enabled in shared crates.

## The build

- **532 packages on Linux and 665 over every target at `cd77a16e5`; 491 and 616 once eight crates went.** `nostr` brought 15 on Linux and 15 over every target, `netdev` 6 and 15, `png` 5 and 5, `ureq` 4, `proptest` 4, `xmltree` 2, `ring` 2 and `tempfile` 1 on each.
- **Bevy, its renderer, its windowing and its audio reach about 400 of the 532.** `cargo metadata`'s graph from `bevy` holds 405 packages on Linux.
- **A crate that another also pulls drops nothing from the lockfile.** `strsim` comes with clap's suggestions; `thiserror`, `derive_more`, `smallvec`, `arrayvec`, `async-lock`, `variadics_please` and `bytes` with Bevy or replicon; `subtle` with rustls; `sha2` with rmcp; `base64` with `bevy_gltf`.
- **Duplicates outside the workspace's reach.** Second versions of `syn`, `thiserror` 1, `hashbrown`, `itertools`, `bitflags` 1, `rustix` 0.38 and `foldhash` 0.1 come from Bevy, wgpu, winit's Wayland stack and criterion.

## The crates kept

- **`criterion`** brings 15 packages on Linux and 13 over every target, to benches alone.
- **`rmcp`** brings 11 and 12, `tokio` under it.
- **`fluent-bundle`** brings 6, its plural rules CLDR's data.
- **`backtrace`** brings 5 to tests alone; the standard library's backtrace gives no frames on stable Rust.
- **`signal-hook`** brings 1, `signal-hook-registry` coming with tokio.
