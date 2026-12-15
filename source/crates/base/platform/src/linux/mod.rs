use std::ffi::OsString;
use std::fs::File;
use std::io::{self, Read};
use std::net::Ipv4Addr;
use std::os::unix::fs::FileExt;
use std::path::Path;

use crate::debug_split::{BuildVar, MoveBy, SplitMove};
use crate::os::{Native, SystemCounts};
use crate::process_counts::StorageBytes;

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

/// The process's memory in pages, its second field the resident: `size resident shared text lib
/// data dt`.
const STATM: &str = "/proc/self/statm";

/// The process's IO, a line of each count, as `read_bytes: 4096`; absent from a kernel built with
/// no task IO accounting.
const IO: &str = "/proc/self/io";

/// The most bytes of `statm` or `io` a read takes: seven numbers, or seven lines of a name and a
/// number of at most 20 digits.
const PROC_LEN: usize = 256;

/// The files of the process's counts, open for good, each read again from its start into one
/// buffer, as a `seq_file` of `/proc` serves a read at any offset whole from the counts of that
/// moment.
#[derive(Debug)]
pub(crate) struct ProcessFiles {
    statm: File,
    io: Option<File>,
    page_bytes: u64,
    text: [u8; PROC_LEN],
}

impl Native {
    pub(crate) fn process_files() -> io::Result<ProcessFiles> {
        let io = match File::open(IO) {
            Ok(file) => Some(file),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error),
        };
        // SAFETY: `sysconf` takes no pointer.
        let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
        let page_bytes = u64::try_from(page).map_err(|_| io::Error::last_os_error())?;
        Ok(ProcessFiles {
            statm: File::open(STATM)?,
            io,
            page_bytes,
            text: [0; PROC_LEN],
        })
    }

    pub(crate) fn read_process_files(files: &mut ProcessFiles) -> io::Result<SystemCounts> {
        let statm = Self::read_whole(&files.statm, &mut files.text)?;
        let resident_pages = statm
            .split_ascii_whitespace()
            .nth(1)
            .and_then(|pages| pages.parse::<u64>().ok())
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "no resident pages"))?;
        let storage = match &files.io {
            Some(file) => Some(Self::storage_of(Self::read_whole(file, &mut files.text)?)?),
            None => None,
        };
        Ok(SystemCounts {
            resident_bytes: resident_pages * files.page_bytes,
            storage,
        })
    }

    /// The text of `file` from its start, which fits `buffer` whole.
    fn read_whole<'b>(file: &File, buffer: &'b mut [u8; PROC_LEN]) -> io::Result<&'b str> {
        let len = file.read_at(buffer, 0)?;
        if len == buffer.len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "a count past its bound",
            ));
        }
        str::from_utf8(&buffer[..len])
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
    }

    /// The `read_bytes` and `write_bytes` of `io`'s lines.
    fn storage_of(io: &str) -> io::Result<StorageBytes> {
        let count = |name: &str| {
            io.lines()
                .find_map(|line| line.strip_prefix(name)?.strip_prefix(':'))
                .and_then(|count| count.trim().parse::<u64>().ok())
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "no storage count"))
        };
        Ok(StorageBytes {
            read: count("read_bytes")?,
            written: count("write_bytes")?,
        })
    }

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
