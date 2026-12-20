# Script call cost

What the 3v3's load, match build and hot script calls cost, in time and in allocations, measured 2026-10-18.

## Machine and method

- **Machine:** a high-end laptop CPU of 32 threads, on mains power, with CI running remotely and no other build.
- **A run:** `./drive.py bench -- --exact <id>` for each case, criterion's defaults, at `3d0368653`. The allocation cases run in their own bench binary, whose global allocator counts each allocation, a growth among them, and report a call's count.

## Load and build

| Case | Time | What it holds |
| --- | ---: | --- |
| `integration/package_load/3v3` | 3.62 ms | The packages read from their files, parsed, checked, and their books built at the fastest rate |
| `integration/match_build/3v3` | 3.59 ms | A match of them built into a world, its books at the session's rate |
| `integration/script_compile/3v3` | 0.743 ms | The compile of every script of the packages into a host with the API bound |
| `integration/script_bind/3v3` | 0.132 ms | The bind of the whole script API into a new host |

- A match build runs once a session, and once a checkpoint in a verifier; no tick runs one.
- Of a build's 3.59 ms, the compile is 21 % and the bind 3.7 %; the books and the world are the rest, about 2.7 ms.

## Calls

| Case | Time a call | What it holds |
| --- | ---: | --- |
| `atomic/script_host/call` | 42.3 ns | An empty hook of two arguments |
| `atomic/script_host/handle` | 47.8 ns | The same, given a handle of a unit's size that shares an `Rc` |
| `atomic/script_host/native` | 227 ns | A hook that makes one call to a registered function |
| `atomic/script_host/native_handle` | 229 ns | A hook whose one call returns a handle |

- A handle argument costs 5.5 ns a call, its box and its reference count together; a handle a call returns, 1.6 ns.
- A call to a registered function costs about 185 ns, the most of each case.

## Allocations

| Case | Allocations a call | What it holds |
| --- | ---: | --- |
| `integration/script_allocations/find` | 181 | `ctx.find` of the enemies within 8 m of a unit of the crowded 3v3, its call started |
| `integration/script_allocations/on_think` | 72 | A creep's `on_think`, its call started |
| `integration/script_allocations/calc_damage` | 85 | The mode's `calc_damage` of a damage of 40, its pure call started |

- Each count is the same in every sample: the calls allocate the same each time.

## An operation

Measured 2026-12-21 on the same machine, by `cargo benches --exact atomic/script_host/operations`, criterion's defaults of the workspace: a hook of a loop of 1,000 iterations, each an addition of a product of a map's field and a comparison, which runs 11,012 operations, its time times its throughput, which criterion takes from the host's count.

| Case | Time a call | Operations a second |
| --- | ---: | ---: |
| `atomic/script_host/operations` | 163.96 µs | 67.16 M |

- An operation costs 14.889 ns, the median's time over its count, the slower of Rhai's statements: a field's read and a call of an operator each count one.
- At that cost a tick of 30 Hz, 1/30 s, runs 2,238,789 operations; the largest power of two within it is 2,097,152.
- Ten budgets, an eight-player session's players', `think` and `mode`, share that tick at 223,878 operations each, whose largest power of two, 131,072, is under the 410,000 of Zero Hour's imported limits: the Zero Hour check with its limits lowered to it failed its skirmish bot's think as over its limit, and its missions' plays.
- Zero Hour's measured frame of the first mission's scripts, 203,616 operations ([Zero Hour](../design/09-zero-hour.md#decisions)), costs 3.03 ms at that rate.

