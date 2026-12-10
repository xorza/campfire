# Dependency audit

Which crates the workspace can stop depending on, by code of its own, and in what order. A
proposal: each item goes as it lands, and the file goes with the last.

## Measure

Counted 2026-12-10 at `cd77a16e5` with `cargo tree --workspace -e normal,build,dev --prune <crate>`,
cargo's own resolver over every member, dev builds included: the packages a crate alone brings. A
floor: a dropped crate may also turn off features it enabled in shared crates.

- **The build holds 532 packages on Linux, 665 over every target.** Bevy, its renderer, windowing
  and audio reach about 400 of the 532; no code of ours shrinks that, only fewer Bevy features.
- **A crate that something else also pulls removes nothing.** `strsim` (clap), `thiserror`,
  `derive_more`, `smallvec`, `arrayvec`, `async-lock`, `variadics_please`, `bytes` (Bevy),
  `subtle` (rustls), `sha2` (rmcp) and `base64` (`bevy_gltf`) stay in the lockfile whatever we write.

## Recommendations

| # | Drop | Packages gone, Linux / all targets | Ships | Replacement |
|---|---|---|---|---|
| 1 | `nostr` | 15 / 15 | yes | NIP-01's event and id through `codec`'s JSON and `common`'s SHA-256, its signature by the `secp256k1` the crate holds, and NIP-19's bech32 of a 32-byte key |
| 2 | `netdev` | 6 / 15 | yes | The default gateway behind `platform`: `/proc/net/route`, a routing `sysctl`, `GetBestRoute` |
| 3 | `png` | 5 / 5 | yes | An RGBA8 PNG encoder on `miniz_oxide`, which the importer holds, and the decoder the tests read with |
| 4 | `ureq` | 4 / 4 | yes | HTTP/1.1 on `std::net` and `httparse`, a router's reply untrusted: 1 MiB, 10 s, no redirect, chunked bounded |
| 5 | `ring` | 2 / 2 | yes | `aws-lc-rs`, which TLS builds, through its ring-compatible `hmac`, `hkdf` and `signature`: a new direct dependency, which waits for approval |
| 6 | `proptest` | 4 / 4 | no | A seeded loop of 10,000 cases, as *Property tests run a fixed seed* asks; a failing case is printed unshrunk |
| 7 | `xmltree` | 2 / 2 | yes | A bounded reader of UPnP's XML and an escaping writer |
| 8 | `tempfile` | 1 / 1 | no | `TestDir` as a folder of a random name under the temp directory, removed on drop |

Together: 492 packages on Linux, 617 over every target. Landed: `nostr`, `png` and `netdev`, which left
504 on Linux and 629 over every target. Besides its own, `nostr` takes a second
`bitcoin_hashes`, `bitcoin-internals` and `hex-conservative` and the `url` and `idna` the port map
refused `igd-next` for; `png` a second `miniz_oxide`; `ring` a second `getrandom`.

## Kept

- **Bevy and its crates.** The engine; a smaller build is a matter of its features.
- **Crypto and transport:** `rustls`, `aws-lc-rs`, `webpki-roots`, `secp256k1`, `quinn-udp`. No
  cryptography of our own.
- **`rhai`, `bevy_replicon`.** The script engine and the replication.
- **`fluent-bundle`** (6). Fluent's plurals carry CLDR's rules (03-game-scripting.md, No human
  text in data or scripts).
- **`rmcp`** (11 / 12) and `tokio` under it. 02-engine-core.md, The official SDK.
- **`criterion`** (15 / 13). Benches alone; a harness of our own is a statistics tool to keep for
  crates nothing ships.
- **`backtrace`** (5). Tests alone; std's backtrace gives no frames on stable.
- **`signal-hook`** (1). One crate for an unsafe signal handler of our own.

## Plan

Each item one commit, in this order: the most packages for the least risk first.

- [ ] **`ureq` → own HTTP/1.1** (`network/net-port-map`). Check: a fake router's answers of a
  length, of chunks and of a closed connection; a reply past 1 MiB, a redirect, a stall past
  the deadline, each refused.
- [ ] **`ring` → `aws-lc-rs`** (`network/net-udp`), once approved. Check: the address token's,
  the reset key's and HKDF's outputs pinned before the change, unmoved.
- [ ] **`proptest` → a seeded case loop** (`sim/math`). Check: every property keeps its cases'
  count and seed.
- [ ] **`xmltree` → own XML** (`network/net-port-map`). Check: each router fixture parses alike;
  a depth or size past its bound and a `DOCTYPE` refused.
- [ ] **`tempfile` → own `TestDir`** (`base/store`). Check: two dirs differ, a dir goes on drop.

## Decisions
