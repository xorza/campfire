# Build priority

How much of a core a program in a scope of its own keeps beside a build's processes, by the priority they run at, measured 2026-12-13, and what each OS lets a user's process take.

## Method

- **Machine:** a high-end laptop CPU of 32 threads, Linux with cgroup v2, whose user manager delegates the `cpu` controller, each terminal and program in a scope of its own, as a desktop starts a game; the NVMe disks on no I/O scheduler, `none`.
- **Load:** 32 shell busy loops, one for each thread, started 1 s before the probe and run for 5 s.
- **Probe:** a 3 s busy loop in a transient scope of its own, `systemd-run --user --scope`, its user and system time read by `time`.
- **Wake-ups:** 2,000 sleeps of 1 ms in Python in a scope of its own, the overshoot of each.

## Results

| Load | Probe's CPU time of 3 s | Overshoot p50 / p99 / max |
| --- | --- | --- |
| none | 2.97 s | 57 / 153 / 301 µs |
| nice 0 | 2.18 s, 73% | 55 / 67 / 3,609 µs |
| nice 19 | 2.86 s, 96% | 55 / 70 / 2,794 µs |
| `SCHED_IDLE` | 2.93 s, 98% | 56 / 122 / 2,171 µs |
| a `CPUWeight=idle` scope | 2.90 s, 97% | 57 / 111 / 2,258 µs |

- **Throughput:** each of the three low settings leaves the probe nearly its whole core, against three quarters beside loops of normal priority; they lie within 2 points of each other, one run each.
- **Wake-ups:** the overshoots' tails reach 2 to 4 ms under every load and do not tell the settings apart: the cores are shared, and the loops at any priority still hold caches and the power budget.

## What a user's process may take

- **Linux:** `RLIMIT_NICE` is 0 (`ulimit -e`), so a user's process cannot lower its nice below where it is nor leave `SCHED_IDLE` for `SCHED_OTHER`, which `sched(7)` allows only within that limit; `SCHED_IDLE` and nice pass to children across `fork` and `exec`.
- **Linux I/O:** the user's cgroups take no `io` controller, and the disks run no I/O scheduler, so neither `ionice` nor an `IOWeight` changes a build's disk share here.
- **Windows:** a process created with `IDLE_PRIORITY_CLASS` or `BELOW_NORMAL_PRIORITY_CLASS` passes it to the processes it creates that name no class of their own ([`CreateProcess`](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-createprocessw)).
- **macOS:** nice passes to children; whether the background state of `setpriority(PRIO_DARWIN_PROCESS, …, PRIO_DARWIN_BG)` passes to them is not documented.
