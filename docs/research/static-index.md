# Static index

Navigation's index of the bodies that stand, before and after it became geometry's `BodyGrid`, measured 2026-12-10.

- **Machine:** a high-end x86-64 laptop CPU, the bench binary pinned to one performance core, the machine otherwise idle.
- **Method:** a worktree for each build, each built by `cargo benches`; the navigation bench binary of each, run in turn, the cases named below alone; the middle of Criterion's interval. Two runs of one binary differ by under 1 %.
- **Builds:** *own*, `61f5ac8bd`, navigation's own buckets in levels, a body in each bucket its box covers, searched by a box; *grid*, `94dd93d2f`, the index a `BodyGrid`, a body in its center's cell alone, a search grown by its level's widest bound, a cell's side any number and a segment's spans in 128 bits; *shift*, the grid with a cell's side a power of two, a segment's spans in 64 bits, and no division for a part that ends at an end of its segment.
- **Cases:** `body_index/update` is one static body entering 250; `near` and `blocks` are 4,096 queries of a walker of 0.5 m among them, the bodies near it and a step of up to 2 m; `steering/steer` and the collision cases are a tick's stage for 1,000 bodies; `pathing_grid/start` is a map's 3,000 boxes placed.

| Case | Own | Grid | Shift | Shift to own |
| --- | ---: | ---: | ---: | ---: |
| `atomic/body_index/update` | 4.63 µs | 6.30 µs | 5.82 µs | +26 % |
| `atomic/body_index/near` | 352.7 µs | 475.5 µs | 389.3 µs | +10 % |
| `atomic/body_index/blocks` | 505.4 µs | 1,178.8 µs | 874.1 µs | +73 % |
| `atomic/steering/read` | 11.76 µs | 12.00 µs | 11.21 µs | −5 % |
| `atomic/steering/steer` | 19.96 ms | 22.48 ms | 21.44 ms | +7 % |
| `integration/collision/crowded` | 1.008 ms | 0.920 ms | 0.888 ms | −12 % |
| `integration/collision/spread` | 175.9 µs | 205.1 µs | 181.6 µs | +3 % |
| `integration/collision/boxes` | 2.066 ms | 1.902 ms | 1.856 ms | −10 % |
| `integration/collision/bridge` | 2.089 ms | 1.926 ms | 1.880 ms | −10 % |
| `integration/pathing_grid/start` | 7.28 ms | 6.96 ms | 6.93 ms | −5 % |

- A query near a walker is 86 ns on its own buckets and 95 ns on the grid; a step's line test 123 ns and 213 ns. The grid's search covers each level's cells grown by that level's widest bound, more rows than a box of buckets a body's box was put in.
- In *grid*, the columns of a row took 38 % of a line test's samples, by their two 128-bit divisions and the divisions by a cell's side; in *shift* they take 26 %, with no division for a step within a row's reach.
- `steering/steer` spends 2.4 % of its samples in the grid, by source file, in *shift*: its 7 % is not the index's, and lies within the 10 % a case moves by where the linker places its code ([Math performance](math-performance.md#machines-and-method)).
- The collision cases hold the Collide stage's other changes between the builds too, the collider's among them.
