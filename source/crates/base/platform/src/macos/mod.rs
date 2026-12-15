use std::mem::MaybeUninit;
use std::net::Ipv4Addr;
use std::path::Path;
use std::{io, ptr};

use libc::{
    AF_INET, CTL_NET, ENOMEM, NET_RT_FLAGS, PF_ROUTE, RTAX_DST, RTAX_GATEWAY, RTAX_MAX,
    RTAX_NETMASK, RTF_GATEWAY, RTF_IFSCOPE, RTF_UP, RTM_VERSION, c_uint, rt_msghdr,
};

use crate::debug_split::{BuildVar, MoveBy, SplitMove};
use crate::os::{Native, SystemCounts};
use crate::process_counts::StorageBytes;

/// The tries of the routing table's read, each sized by the one before: a route the kernel adds
/// between the size's ask and the read refuses it with `ENOMEM`.
const DUMP_TRIES: usize = 3;

/// The most bytes of the routing table it reads: some 200 a route, far past any host's table.
const DUMP_LEN: usize = 1 << 24;

/// The offsets in a routing message of its length, its version, its flags and its addresses'
/// bits, as `<net/route.h>` lays `rt_msghdr` out.
const MSGLEN: usize = 0;
const VERSION: usize = 2;
const FLAGS: usize = 8;
const ADDRS: usize = 12;

/// The highest nice, the lowest priority POSIX lets a user give, which children inherit.
const NICE_MAX: libc::c_int = 19;

/// The process's usage as `proc_pid_rusage` writes it, which each read writes whole again.
#[derive(Debug)]
pub(crate) struct ProcessFiles {
    usage: MaybeUninit<libc::rusage_info_v4>,
}

impl Native {
    pub(crate) fn process_files() -> io::Result<ProcessFiles> {
        let mut files = ProcessFiles {
            usage: MaybeUninit::uninit(),
        };
        Self::read_process_files(&mut files)?;
        Ok(files)
    }

    /// The resident memory and the storage's bytes of `proc_pid_rusage`'s fourth version, of
    /// macOS 10.14 on.
    pub(crate) fn read_process_files(files: &mut ProcessFiles) -> io::Result<SystemCounts> {
        // SAFETY: `getpid` takes no pointer, and the usage's buffer is a whole `rusage_info_v4`,
        // the flavor named, which outlives the call.
        let status = unsafe {
            libc::proc_pid_rusage(
                libc::getpid(),
                libc::RUSAGE_INFO_V4,
                files.usage.as_mut_ptr().cast(),
            )
        };
        if status != 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the call succeeded, so it wrote the whole buffer.
        let usage = unsafe { files.usage.assume_init_ref() };
        Ok(SystemCounts {
            resident_bytes: usage.ri_resident_size,
            storage: Some(StorageBytes {
                read: usage.ri_diskio_bytesread,
                written: usage.ri_diskio_byteswritten,
            }),
        })
    }

    /// Gives the calling process nice 19, which a user's process cannot lower again.
    pub(crate) fn lower_priority() -> io::Result<()> {
        // SAFETY: `setpriority` of the calling process takes no pointer.
        let status = unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, NICE_MAX) };
        if status == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }

    /// The physical memory, `hw.memsize`, times the share of it the kernel's memory pressure
    /// counts available, `kern.memorystatus_level`, a percent.
    pub(crate) fn available_memory() -> io::Result<u64> {
        let total: u64 = Self::sysctl_value(c"hw.memsize")?;
        let level: u32 = Self::sysctl_value(c"kern.memorystatus_level")?;
        Ok(total / 100 * u64::from(level.min(100)))
    }

    /// The value of the `sysctl` of `name`, of the type `T` it holds.
    fn sysctl_value<T: Default>(name: &core::ffi::CStr) -> io::Result<T> {
        let mut value = T::default();
        let mut len = size_of::<T>();
        let read = unsafe {
            libc::sysctlbyname(
                name.as_ptr(),
                (&raw mut value).cast(),
                &raw mut len,
                ptr::null_mut(),
                0,
            )
        };
        if read != 0 {
            return Err(io::Error::last_os_error());
        }
        if len != size_of::<T>() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "a sysctl of another size",
            ));
        }
        Ok(value)
    }

    pub(crate) fn default_gateway() -> io::Result<Option<Ipv4Addr>> {
        Ok(Self::gateway_in(&Self::route_dump()?))
    }

    /// The kernel's IPv4 routes through a gateway, each a routing message.
    fn route_dump() -> io::Result<Vec<u8>> {
        let mut mib = [CTL_NET, PF_ROUTE, 0, AF_INET, NET_RT_FLAGS, RTF_GATEWAY];
        let names = c_uint::try_from(mib.len()).expect("six names");
        for _ in 0..DUMP_TRIES {
            let mut len = 0;
            // The size of the table, asked with no buffer.
            let asked = unsafe {
                libc::sysctl(
                    mib.as_mut_ptr(),
                    names,
                    ptr::null_mut(),
                    &raw mut len,
                    ptr::null_mut(),
                    0,
                )
            };
            if asked != 0 {
                return Err(io::Error::last_os_error());
            }
            if len > DUMP_LEN {
                return Err(io::Error::from_raw_os_error(ENOMEM));
            }
            let mut dump = vec![0_u8; len];
            let read = unsafe {
                libc::sysctl(
                    mib.as_mut_ptr(),
                    names,
                    dump.as_mut_ptr().cast(),
                    &raw mut len,
                    ptr::null_mut(),
                    0,
                )
            };
            if read == 0 {
                dump.truncate(len);
                return Ok(dump);
            }
            let error = io::Error::last_os_error();
            if error.raw_os_error() != Some(ENOMEM) {
                return Err(error);
            }
        }
        Err(io::Error::from_raw_os_error(ENOMEM))
    }

    /// The gateway of `dump`'s default route, routing messages one after another: a route up,
    /// through a gateway, to `0.0.0.0` under a mask of no bit, its gateway an IPv4 address; the
    /// first unscoped one, else the first scoped to an interface, as macOS keeps one of each
    /// interface beside the primary. A message of another version or short of its header ends
    /// the walk, as nothing after it can be found.
    fn gateway_in(dump: &[u8]) -> Option<Ipv4Addr> {
        let header = size_of::<rt_msghdr>();
        let mut rest = dump;
        let mut scoped = None;
        while let Some(len) = rest.get(MSGLEN..MSGLEN + 2) {
            let len = usize::from(u16::from_ne_bytes([len[0], len[1]]));
            if len < header || len > rest.len() {
                break;
            }
            let (message, after) = rest.split_at(len);
            rest = after;
            if i32::from(message[VERSION]) != RTM_VERSION {
                break;
            }
            let word =
                |at: usize| i32::from_ne_bytes(message[at..at + 4].try_into().expect("4 bytes"));
            let (flags, addrs) = (word(FLAGS), word(ADDRS));
            if flags & (RTF_UP | RTF_GATEWAY) != RTF_UP | RTF_GATEWAY {
                continue;
            }
            let Some(gateway) = Self::default_route(&message[header..], addrs) else {
                continue;
            };
            if flags & RTF_IFSCOPE == 0 {
                return Some(gateway);
            }
            scoped = scoped.or(Some(gateway));
        }
        scoped
    }

    /// The gateway of the route whose addresses are `addresses`, those of the bits of `addrs`
    /// in order, each a socket address padded to four bytes; none for a route to another
    /// destination or under a mask of a bit.
    fn default_route(addresses: &[u8], addrs: i32) -> Option<Ipv4Addr> {
        let mut at = 0;
        let mut destination = None;
        let mut gateway = None;
        let mut masked = false;
        for index in 0..RTAX_MAX {
            if addrs & (1 << index) == 0 {
                continue;
            }
            let address = addresses.get(at..)?;
            let len = usize::from(*address.first()?);
            let address = address.get(..len.max(1))?;
            match index {
                RTAX_DST => destination = Self::ipv4(address),
                RTAX_GATEWAY => gateway = Self::ipv4(address),
                // A mask keeps only its significant bytes, its length 0 for a mask of none.
                RTAX_NETMASK => masked = address.iter().skip(4).any(|&byte| byte != 0),
                _ => {}
            }
            // `<net/route.h>`'s `ROUNDUP`: four bytes for an empty address.
            at += if len == 0 { 4 } else { len.next_multiple_of(4) };
        }
        let default = destination == Some(Ipv4Addr::UNSPECIFIED) && !masked;
        gateway.filter(|gateway| default && !gateway.is_unspecified())
    }

    /// The address of `address`, a `sockaddr_in`: its length, its family `AF_INET`, its port,
    /// and its four bytes in network order.
    fn ipv4(address: &[u8]) -> Option<Ipv4Addr> {
        let family = i32::from(*address.get(1)?);
        let bytes: [u8; 4] = address.get(4..8)?.try_into().ok()?;
        (family == AF_INET).then(|| Ipv4Addr::from(bytes))
    }

    /// Cargo packs each binary's debug info into a `.dSYM` beside it.
    pub(crate) const DEBUG_BUILD_VARS: &[BuildVar] = &[BuildVar {
        name: "CARGO_PROFILE_RELEASE_SPLIT_DEBUGINFO",
        value: "packed",
    }];

    /// `strip -S` of the binary into `out`, and its `.dSYM` copied beside it by `ditto`, which
    /// copies a bundle whole.
    pub(crate) fn debug_moves(name: &str, built: &Path, out: &Path) -> Vec<SplitMove> {
        let bundle = format!("{name}.dSYM");
        vec![
            SplitMove {
                makes: "strip",
                by: MoveBy::Tool {
                    program: "strip",
                    args: vec![
                        "-S".into(),
                        "-o".into(),
                        out.join(name).into(),
                        built.into(),
                    ],
                },
            },
            SplitMove {
                makes: "debug",
                by: MoveBy::Tool {
                    program: "ditto",
                    args: vec![
                        built.with_file_name(&bundle).into(),
                        out.join(&bundle).into(),
                    ],
                },
            },
        ]
    }
}

#[cfg(test)]
mod tests;
