//! Game client. `join` joins a session over the stack's UDP, predicts the player's own avatar, and
//! draws the match; a left click or drag selects the player's own units, and a right click orders
//! them. With `--bot <orders file>`, it opens no window and renders nothing, and plays the file's
//! `OrderScript` instead. With `--key <file>`, the player's main key is the file's, made when
//! missing; without it, the player is a new key each run. With `--data <directory>`, the client
//! writes the newest receipt of its session there; without it, it writes none. `local` plays the
//! mode alone on a local server, a thread of its own process, whose data goes in `server` under
//! the data directory, `--data` then needed; each `--server-bot <slot>=<bot>` gives the server the
//! mode's bot of that name there, and each `--server-orders <slot>=<orders file>` a bot of that
//! order script, and every other slot but the player's is open. With `--spectate` too, the client
//! holds no slot, so a bot may hold slot 0, and watches every unit as the local server's one
//! spectator; a match of bots alone starts as it joins. A local match pauses and plays on, steps
//! its speed through 0.5, 1, 2 and 4 times, saves, and loads its latest save by the keys of the
//! mode's keys file, which names each act. `report` opens a report the client wrote.
//!
//! `shell --data <directory> <mode>` opens the mode's main menu, whose setup starts each match as
//! a `local` client of its own process, in that data directory.
//!
//! Logs go to standard error, filtered by `RUST_LOG` (`info`, and the renderer's warnings, by
//! default). With `CAMPFIRE_LOG` set to a path, they also go there as JSON lines, filtered by
//! `CAMPFIRE_LOG_FILTER` (Campfire's `debug` by default) with the directives of
//! `CAMPFIRE_LOG_FILTER_EXTRA` added. A match the shell starts writes to that path with `.match`
//! after it.

use std::process::ExitCode;

use campfire_vitals::CountingAllocator;

/// The process's allocator, which its vitals read: a static, as Rust takes the global allocator
/// only as one (02-engine-core.md, A counting allocator ships).
#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator::new();

fn main() -> ExitCode {
    campfire_client::run(&ALLOCATOR)
}
