use std::ffi::OsString;
use std::fs::File;
use std::io::{self, Read};
use std::net::Ipv4Addr;
use std::path::Path;

use crate::debug_split::{BuildVar, MoveBy, SplitMove};
use crate::os::Native;

/// Linux's table of IPv4 routes, one line of each, the kernel's `%08X` of each address in host
/// order.
const ROUTES: &str = "/proc/net/route";

/// The most bytes of the routes it reads: some 128 a route, far past any host's table.
const ROUTES_LEN: u64 = 1 << 20;

/// Linux's count of the system's memory, a line of each, as `MemAvailable:   12345 kB`.
const MEMINFO: &str = "/proc/meminfo";

/// The most bytes of the count it reads: some 50 lines of 30 bytes.
const MEMINFO_LEN: u64 = 1 << 16;

/// A route's flags of `<linux/route.h>`: the route is up, and its next hop a gateway.
const RTF_UP: u32 = 0x1;
const RTF_GATEWAY: u32 = 0x2;

impl Native {
    /// Moves the calling process to `SCHED_IDLE`, which runs it only on a core no other policy's
    /// thread wants, and which a user's process cannot leave.
    pub(crate) fn lower_priority() -> io::Result<()> {
        let param = libc::sched_param { sched_priority: 0 };
        // SAFETY: `param` is a valid `sched_param` that outlives the call.
        let status = unsafe { libc::sched_setscheduler(0, libc::SCHED_IDLE, &raw const param) };
        if status == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }

    pub(crate) fn available_memory() -> io::Result<u64> {
        let mut count = String::new();
        File::open(MEMINFO)?
            .take(MEMINFO_LEN)
            .read_to_string(&mut count)?;
        Self::available_of(&count)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "no MemAvailable line"))
    }

    /// The bytes of `count`'s `MemAvailable` line, which the kernel writes in KiB; none when it
    /// holds no such line, as a kernel before 3.14 writes.
    fn available_of(count: &str) -> Option<u64> {
        let line = count
            .lines()
            .find_map(|line| line.strip_prefix("MemAvailable:"))?;
        let kib: u64 = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
        kib.checked_mul(1024)
    }

    pub(crate) fn default_gateway() -> io::Result<Option<Ipv4Addr>> {
        let mut table = String::new();
        File::open(ROUTES)?
            .take(ROUTES_LEN)
            .read_to_string(&mut table)?;
        Ok(Self::gateway_of(&table))
    }

    /// The gateway of `table`'s default route of the lowest metric, the first of equal ones, as
    /// the kernel takes it: a route up, through a gateway, to `0.0.0.0` under the mask `0.0.0.0`.
    /// A line of other columns is passed over.
    fn gateway_of(table: &str) -> Option<Ipv4Addr> {
        let routes = table.lines().skip(1).filter_map(|line| {
            let columns: Vec<&str> = line.split_whitespace().collect();
            let hex = |at: usize| u32::from_str_radix(columns.get(at)?, 16).ok();
            let [destination, gateway, flags, mask] = [hex(1)?, hex(2)?, hex(3)?, hex(7)?];
            let metric: u32 = columns.get(6)?.parse().ok()?;
            let default = destination == 0 && mask == 0 && gateway != 0;
            let through = flags & (RTF_UP | RTF_GATEWAY) == RTF_UP | RTF_GATEWAY;
            (default && through).then(|| (metric, Ipv4Addr::from(gateway.to_ne_bytes())))
        });
        let mut best: Option<(u32, Ipv4Addr)> = None;
        for (metric, gateway) in routes {
            if best.is_none_or(|(least, _)| metric < least) {
                best = Some((metric, gateway));
            }
        }
        best.map(|(_, gateway)| gateway)
    }

    /// Linux and the other Unix systems keep the debug info in the binary, which `objcopy` then
    /// moves out: Cargo's packed split keeps skeleton DWARF in the binary, so a strip of it
    /// orphans the `.dwp`.
    pub(crate) const DEBUG_BUILD_VARS: &[BuildVar] = &[];

    /// `objcopy --only-keep-debug` into `<name>.debug`, then `--strip-debug` with a GNU debug
    /// link to that file, as GDB and the distributions' debuginfo packages read it.
    pub(crate) fn debug_moves(name: &str, built: &Path, out: &Path) -> Vec<SplitMove> {
        let debug = out.join(format!("{name}.debug"));
        let mut link = OsString::from("--add-gnu-debuglink=");
        link.push(&debug);
        vec![
            SplitMove {
                makes: "debug",
                by: MoveBy::Tool {
                    program: "objcopy",
                    args: vec!["--only-keep-debug".into(), built.into(), debug.into()],
                },
            },
            SplitMove {
                makes: "strip",
                by: MoveBy::Tool {
                    program: "objcopy",
                    args: vec![
                        "--strip-debug".into(),
                        link,
                        built.into(),
                        out.join(name).into(),
                    ],
                },
            },
        ]
    }
}

#[cfg(test)]
mod tests;
