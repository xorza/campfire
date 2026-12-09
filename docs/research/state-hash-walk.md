# State hash walk

What a query of each state type's holders, in place of a walk of every entity, changes in the state hash and the snapshot, measured 2026-10-18.

## Machine and method

- **Machine:** Intel Core i9-13980HX, 32 threads, Linux 7.2, a laptop on mains power, with CI running remotely and no other build.
- **A run:** `./drive.py bench -- 'integration/state_hash|integration/snapshot/all'`, criterion's defaults, over the bench's world of 1,000 units of eight component types. The walk, at `581a66b5a`, is the baseline: each type walks the entity index in stable-id order and reads its value of each entity. The query form reads each type's holders by a query that admits the disabled and the unpredicted, collects them with their ids, and sorts them by id before it encodes them.

## Results

| Case | The walk | The query | Change |
| --- | ---: | ---: | ---: |
| `integration/state_hash/all` | 101.0 µs | 105.8 µs | +4.8 % |
| `integration/state_hash/by_type` | 101.0 µs | 105.8 µs | +5.0 % |
| `integration/snapshot/all` | 99.9 µs | 105.8 µs | +5.9 % |

- The query form is slower in each case: its collection and sort cost more than the walk's lookups.
- About 12.5 ns of each value's cost, 100 µs over 8,000 values, is its encoding and hashing, which neither form changes.

## The index walked once, measured 2026-12-09

- **Why:** a match a test records takes two hashes a tick, its state's and its copy's, and at the 3v3's first wave, 58 entities and 108 state types, one hash took 141 µs beside a tick of 184 µs. Each type walked the entity index's tree, found each entity's archetype and looked its component id up by type, for every entity, holder or not; and scanned every archetype to learn whether any holds it.
- **The change:** a hash or a snapshot gathers once the entities in id order, each with its reference, which holds its archetype, and the set of component ids some entity holds, in two allocations a hash. A type then asks each reference whether its archetype holds the type's id, and reads the value of a holder alone. The bytes are the same: every golden record holds.
- **Method:** the same machine; the test build, the dev profile, which is the build that pays the cost; the least mean of 20 rounds of 200 hashes for the dense world, and the mean of 1,000 for the 3v3, each in one process. No bench build was run: `integration/state_hash/all_3v3` and `integration/state_hash/all` are the cases to run for the release's figures.

| World | Before | After | Change |
| --- | ---: | ---: | ---: |
| The 3v3 at tick 2,800: 58 entities, 108 types, one hash | 141.0 µs | 71.5 µs | −49 % |
| The bench's world of 1,000 units of eight types, one hash | 285.1 µs | 204.0 µs | −28 % |
| The same world, one snapshot | 285.2 µs | 204.7 µs | −28 % |

- The walk is faster where every unit holds every type and where few do, so it needs no share of holders at which to choose a route.
- What is left at the 3v3's wave is the encoding and the hash of each type, a hasher for each of the 108.
