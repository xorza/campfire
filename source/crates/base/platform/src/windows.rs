#![expect(
    unsafe_code,
    reason = "the `windows` crate's calls are Win32's C API, which Rust calls unsafe (02-engine-core.md, Unsafe only where an outside API asks)"
)]

use std::fs::{self, File, OpenOptions};
use std::net::Ipv4Addr;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::{FileExt, MetadataExt, OpenOptionsExt};
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::os::windows::process::CommandExt;
use std::path::{self, Path};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use std::{io, process, ptr, thread};

use socket2::Socket;
use windows::Win32::Foundation::{
    ERROR_NETWORK_UNREACHABLE, FILETIME, GENERIC_WRITE, HANDLE, HLOCAL, NO_ERROR, WIN32_ERROR,
};
use windows::Win32::NetworkManagement::IpHelper::{
    GetBestRoute, MIB_IPFORWARDROW, MIB_IPROUTE_TYPE_INDIRECT,
};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo,
    SDDL_REVISION_1, SE_FILE_OBJECT,
};
use windows::Win32::Security::{
    ACCESS_ALLOWED_ACE, ACE_HEADER, ACL, DACL_SECURITY_INFORMATION, GetAce,
    GetSecurityDescriptorLength, GetTokenInformation, LookupAccountSidW,
    OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES, SID_NAME_USE,
    TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows::Win32::Storage::FileSystem::{
    CREATE_NEW, CreateDirectoryW, CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_ATTRIBUTE_REPARSE_POINT,
    FILE_CREATION_DISPOSITION, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_SHARE_DELETE, FILE_SHARE_MODE, FILE_SHARE_READ, FILE_SHARE_WRITE, FlushFileBuffers,
    MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW, OPEN_ALWAYS, OPEN_EXISTING,
};
use windows::Win32::System::Console::{
    CTRL_CLOSE_EVENT, CTRL_LOGOFF_EVENT, CTRL_SHUTDOWN_EVENT, SetConsoleCtrlHandler,
};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::SystemServices::{
    ACCESS_ALLOWED_ACE_TYPE, ACCESS_ALLOWED_CALLBACK_ACE_TYPE,
    ACCESS_ALLOWED_CALLBACK_OBJECT_ACE_TYPE, ACCESS_ALLOWED_COMPOUND_ACE_TYPE,
    ACCESS_ALLOWED_OBJECT_ACE_TYPE,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetProcessTimes, IDLE_PRIORITY_CLASS, OpenProcessToken,
};
use windows::core::{BOOL, Error, HSTRING, Owned, PWSTR};

use crate::debug_split::{BuildVar, MoveBy, SplitMove};
use crate::no_follow::NoFollowOpen;
use crate::process_counts::ProcessReading;
use crate::stop_signals::StopSignals;

/// The Windows side of the platform layer: a security descriptor given as a file or directory is
/// made keeps it its user's only, `MoveFileExW` writes a rename through, and `FlushFileBuffers`
/// on a directory's handle keeps its names. A stop's event reaches a console's handler, which
/// Windows runs on a thread of its own. A shared port takes `SO_REUSEADDR`.
#[derive(Debug)]
pub(crate) struct Native;

/// The flag a stop's event raises: a static, as `SetConsoleCtrlHandler` gives its handler no data
/// of its caller's.
static STOP: OnceLock<Arc<AtomicBool>> = OnceLock::new();

/// Whom the one entry of an owner-only descriptor reaches: the object alone, a file, or also
/// the files and directories a directory comes to hold.
#[derive(Debug, Clone, Copy)]
enum Reach {
    Object,
    Children,
}

/// The owner-only descriptors, of a file's reach and of a directory's: each the bytes of the
/// self-relative descriptor its SDDL makes, in words so its fields stand aligned, which a
/// creation reads and nothing writes. Built once a process, as the user it runs as never changes,
/// where each file made built its own of five calls; a static, as the store's every creation
/// reaches it with no owner between, written once and read only after.
static USER_ONLY: OnceLock<[Box<[u64]>; 2]> = OnceLock::new();

/// The accounts besides the user that a private key's file may name, as OpenSSH for Windows lets
/// them: `LocalSystem`, the Administrators group and `TrustedInstaller`, which can take any file.
const TRUSTED: [&str; 3] = [
    "S-1-5-18",
    "S-1-5-32-544",
    "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464",
];

/// The share mode std's `OpenOptions` gives a file, so a file made here opens as std's do.
const SHARE: FILE_SHARE_MODE =
    FILE_SHARE_MODE(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0 | FILE_SHARE_DELETE.0);

/// From this many UTF-16 units, std passes a path in its verbatim form, past Win32's 260; a
/// directory's path leaves room for an 8.3 name.
const LONG: usize = 248;

/// A `FILETIME`'s ticks in a second: it counts 100 ns.
const FILETIME_TICKS: u64 = 10_000_000;

/// The process's memory as `GetProcessMemoryInfo` writes it, which each read writes again. Windows
/// keeps no count of the process's storage alone: `GetProcessIoCounters` counts the bytes of its
/// files, devices and network together.
#[derive(Debug)]
pub(crate) struct ProcessSource {
    memory: PROCESS_MEMORY_COUNTERS,
}

impl Native {
    pub(crate) fn process_source() -> io::Result<ProcessSource> {
        let mut source = ProcessSource {
            memory: PROCESS_MEMORY_COUNTERS::default(),
        };
        Self::read_process(&mut source)?;
        Ok(source)
    }

    pub(crate) fn read_process(source: &mut ProcessSource) -> io::Result<ProcessReading> {
        let size = u32::try_from(size_of::<PROCESS_MEMORY_COUNTERS>()).expect("a small struct");
        // SAFETY: the current process's pseudo-handle needs no closing, and the counters are a
        // whole `PROCESS_MEMORY_COUNTERS` of the size given, which outlives the call.
        unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &raw mut source.memory, size) }
            .map_err(io_error)?;
        let [mut created, mut exited, mut system, mut user] = [FILETIME::default(); 4];
        // SAFETY: each time is a `FILETIME` that outlives the call.
        unsafe {
            GetProcessTimes(
                GetCurrentProcess(),
                &raw mut created,
                &raw mut exited,
                &raw mut system,
                &raw mut user,
            )
        }
        .map_err(io_error)?;
        Ok(ProcessReading {
            resident_bytes: u64::try_from(source.memory.WorkingSetSize).expect("a 64-bit size"),
            user_time: Self::time_of(user),
            system_time: Self::time_of(system),
            faults: None,
            switches: None,
            storage: None,
        })
    }

    fn time_of(time: FILETIME) -> Duration {
        let ticks = (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
        let nanos = u32::try_from(ticks % FILETIME_TICKS).expect("under a second") * 100;
        Duration::new(ticks / FILETIME_TICKS, nanos)
    }

    pub(crate) fn set_background(command: &mut Command) {
        command.creation_flags(IDLE_PRIORITY_CLASS.0);
    }

    pub(crate) fn available_memory() -> io::Result<u64> {
        let mut status = MEMORYSTATUSEX {
            dwLength: u32::try_from(size_of::<MEMORYSTATUSEX>()).expect("a small struct"),
            ..MEMORYSTATUSEX::default()
        };
        unsafe { GlobalMemoryStatusEx(&raw mut status) }.map_err(io_error)?;
        Ok(status.ullAvailPhys)
    }

    pub(crate) fn default_gateway() -> io::Result<Option<Ipv4Addr>> {
        let mut route = MIB_IPFORWARDROW::default();
        // The route to `0.0.0.0`, which the stack takes for a packet to the internet.
        let code = WIN32_ERROR(unsafe { GetBestRoute(0, None, &raw mut route) });
        if code == ERROR_NETWORK_UNREACHABLE {
            return Ok(None);
        }
        if code != NO_ERROR {
            return Err(io::Error::from_raw_os_error(code.0.cast_signed()));
        }
        // An indirect route's next hop is its gateway, in network order.
        let indirect = unsafe { route.Anonymous1.ForwardType } == MIB_IPROUTE_TYPE_INDIRECT;
        let gateway = Ipv4Addr::from(route.dwForwardNextHop.to_ne_bytes());
        Ok((indirect && !gateway.is_unspecified()).then_some(gateway))
    }

    /// The MSVC linker writes each binary's PDB beside it already.
    pub(crate) const DEBUG_BUILD_VARS: &[BuildVar] = &[];

    /// The binary and its PDB, which Cargo names after the crate, `-` taken for `_`, copied to
    /// `out`.
    pub(crate) fn debug_moves(name: &str, built: &Path, out: &Path) -> Vec<SplitMove> {
        let pdb = format!("{}.pdb", name.replace('-', "_"));
        let binary = built.file_name().expect("a binary's path names a file");
        vec![
            SplitMove {
                makes: "binary",
                by: MoveBy::Copy {
                    from: built.to_owned(),
                    to: out.join(binary),
                },
            },
            SplitMove {
                makes: "debug",
                by: MoveBy::Copy {
                    from: built.with_file_name(&pdb),
                    to: out.join(&pdb),
                },
            },
        ]
    }

    pub(crate) fn share_port(socket: &Socket) -> io::Result<()> {
        socket.set_reuse_address(true)
    }

    pub(crate) fn create_user_only(path: &Path) -> io::Result<File> {
        Self::create_file(path, CREATE_NEW)
    }

    pub(crate) fn open_user_only(path: &Path) -> io::Result<File> {
        Self::create_file(path, OPEN_ALWAYS)
    }

    /// The file at `path` for writing, as `disposition` makes or opens it, its user's only when
    /// made.
    fn create_file(path: &Path, disposition: FILE_CREATION_DISPOSITION) -> io::Result<File> {
        let path = wide(path)?;
        let attributes = attributes(user_only(Reach::Object)?);
        // SAFETY: `attributes` lives through the call, and the descriptor it points to as long as
        // the process.
        let handle = unsafe {
            CreateFileW(
                &path,
                GENERIC_WRITE.0,
                SHARE,
                Some(&raw const attributes),
                disposition,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )
        }
        .map_err(io_error)?;
        // SAFETY: an open handle that nothing else owns.
        Ok(unsafe { File::from_raw_handle(handle.0) })
    }

    pub(crate) fn create_dir_user_only(path: &Path) -> io::Result<()> {
        let path = wide(path)?;
        // Its entry is inherited, so a file made in it by another way is its user's only too.
        let attributes = attributes(user_only(Reach::Children)?);
        // SAFETY: as in `create_file`.
        unsafe { CreateDirectoryW(&path, Some(&raw const attributes)) }.map_err(io_error)
    }

    pub(crate) fn exposure(file: &File) -> io::Result<Option<String>> {
        let mut owner = PSID::default();
        let mut dacl = ptr::null_mut();
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        // SAFETY: the handle stays open while `file` lives, and each out pointer is valid.
        unsafe {
            GetSecurityInfo(
                HANDLE(file.as_raw_handle()),
                SE_FILE_OBJECT,
                OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
                Some(&raw mut owner),
                None,
                Some(&raw mut dacl),
                None,
                Some(&raw mut descriptor),
            )
        }
        .ok()
        .map_err(io_error)?;
        // SAFETY: the descriptor the call allocated, which this alone frees, as the function ends.
        let _descriptor = unsafe { Owned::new(HLOCAL(descriptor.0)) };
        Self::exposed(owner, dacl)
    }

    /// Who besides the user may open a file whose owner is `owner` and whose DACL is `dacl`, as
    /// OpenSSH for Windows judges a private key: its owner and each entry that allows access must
    /// name the user or a trusted account, and a file with no DACL is open to all. An allowing
    /// entry of a kind OpenSSH passes over, which names its account another way, is taken as
    /// another's. Both point into a security descriptor that lives through the call.
    fn exposed(owner: PSID, dacl: *const ACL) -> io::Result<Option<String>> {
        let user = user_sid()?;
        let trusted = |sid: &str| sid == user || TRUSTED.contains(&sid);
        let mut others = Vec::new();
        let owner_sid = sid_text(owner)?;
        if !trusted(&owner_sid) {
            others.push(format!("{} (its owner)", account(owner, &owner_sid)));
        }
        if dacl.is_null() {
            others.push("everyone, as it has no DACL".to_owned());
        } else {
            // SAFETY: a DACL the descriptor holds.
            let count = unsafe { (*dacl).AceCount };
            for index in 0..u32::from(count) {
                let mut ace = ptr::null_mut();
                // SAFETY: an index below the DACL's count, and a valid out pointer.
                unsafe { GetAce(dacl, index, &raw mut ace) }.map_err(io_error)?;
                // SAFETY: every entry starts with its header.
                let kind = u32::from(unsafe { (*ace.cast::<ACE_HEADER>()).AceType });
                match kind {
                    ACCESS_ALLOWED_ACE_TYPE | ACCESS_ALLOWED_CALLBACK_ACE_TYPE => {
                        // SAFETY: an entry of either kind is laid out as an `ACCESS_ALLOWED_ACE`,
                        // whose SID starts at its `SidStart`.
                        let sid = PSID(unsafe {
                            (&raw mut (*ace.cast::<ACCESS_ALLOWED_ACE>()).SidStart).cast()
                        });
                        let text = sid_text(sid)?;
                        if !trusted(&text) {
                            others.push(account(sid, &text));
                        }
                    }
                    ACCESS_ALLOWED_OBJECT_ACE_TYPE
                    | ACCESS_ALLOWED_CALLBACK_OBJECT_ACE_TYPE
                    | ACCESS_ALLOWED_COMPOUND_ACE_TYPE => {
                        others.push(format!("an account an entry of kind {kind} lets in"));
                    }
                    _ => {}
                }
            }
        }
        others.sort_unstable();
        others.dedup();
        Ok((!others.is_empty()).then(|| others.join(", ")))
    }

    pub(crate) fn rename(from: &Path, to: &Path) -> io::Result<()> {
        let (from, to) = (wide(from)?, wide(to)?);
        // SAFETY: two paths, which live through the call.
        unsafe {
            MoveFileExW(
                &from,
                &to,
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        }
        .map_err(io_error)
    }

    /// `MoveFileExW` with no `MOVEFILE_REPLACE_EXISTING` fails with `ERROR_ALREADY_EXISTS` when a
    /// file holds `to`.
    pub(crate) fn create_name(from: &Path, to: &Path) -> io::Result<()> {
        let (from, to) = (wide(from)?, wide(to)?);
        // SAFETY: two paths, which live through the call.
        unsafe { MoveFileExW(&from, &to, MOVEFILE_WRITE_THROUGH) }.map_err(io_error)
    }

    /// A directory opens only with `FILE_FLAG_BACKUP_SEMANTICS`; reading gives `READ_CONTROL`,
    /// which its security descriptor needs.
    pub(crate) fn open_dir(path: &Path) -> io::Result<File> {
        OpenOptions::new()
            .read(true)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0)
            .open(path)
    }

    /// Fills `buf` from `offset`, a `ReadFile` with the offset at a time, as `seek_read` gives it,
    /// until it is full or the file ends.
    pub(crate) fn read_exact_at(
        file: &File,
        mut buf: &mut [u8],
        mut offset: u64,
    ) -> io::Result<()> {
        while !buf.is_empty() {
            match file.seek_read(buf, offset) {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(read) => {
                    buf = &mut buf[read..];
                    offset += u64::try_from(read).expect("a read fits u64");
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }

    /// A reparse point that is no link, as a cloud file's placeholder, opens again without the
    /// flag, which would open it without its data, as cap-std opens one; a link put in its place
    /// in the moment between is followed.
    pub(crate) fn open_no_follow(path: &Path) -> io::Result<NoFollowOpen> {
        // The name's kind first, as PostgreSQL checks a key file's: Windows opens no directory
        // as a file. The handle's own kind is checked again after the open, so a link or a
        // directory put in its place in the moment between is still refused.
        let named = fs::symlink_metadata(path)?;
        if named.is_symlink() {
            return Ok(NoFollowOpen::Link);
        }
        if !named.is_file() {
            return Ok(NoFollowOpen::NotFile);
        }
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
            .open(path)?;
        let metadata = file.metadata()?;
        if metadata.file_type().is_symlink() {
            return Ok(NoFollowOpen::Link);
        }
        let (file, metadata) = if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0 {
            (file, metadata)
        } else {
            drop(file);
            let file = File::open(path)?;
            let metadata = file.metadata()?;
            (file, metadata)
        };
        Ok(if metadata.is_file() {
            NoFollowOpen::File { file, metadata }
        } else {
            NoFollowOpen::NotFile
        })
    }

    pub(crate) fn sync_dir(directory: &Path) -> io::Result<()> {
        let path = wide(directory)?;
        // SAFETY: a path that lives through the call, and no security attributes.
        let handle = unsafe {
            CreateFileW(
                &path,
                GENERIC_WRITE.0,
                SHARE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS,
                None,
            )
        }
        .map_err(io_error)?;
        // SAFETY: an open handle that nothing else owns.
        let handle = unsafe { Owned::new(handle) };
        // SAFETY: the handle is open, with write access, until it drops.
        unsafe { FlushFileBuffers(*handle) }.map_err(io_error)
    }

    pub(crate) fn catch_stop(received: &Arc<AtomicBool>) -> io::Result<()> {
        STOP.set(Arc::clone(received))
            .expect("`StopSignals::catch` runs once in a process");
        // SAFETY: a handler of the routine's signature, which lives as long as the process.
        unsafe { SetConsoleCtrlHandler(Some(Self::on_console_event), true) }.map_err(io_error)
    }

    /// Raises the stop's flag at the console's `event`, or ends the process at a second; on a
    /// close, logoff or shutdown, which end the process once the handler returns, waits for its
    /// exit.
    extern "system" fn on_console_event(event: u32) -> BOOL {
        let received = STOP.get().expect("the handler is set after its flag");
        if received.swap(true, Ordering::SeqCst) {
            process::exit(i32::from(StopSignals::EXIT_CODE));
        }
        if matches!(
            event,
            CTRL_CLOSE_EVENT | CTRL_LOGOFF_EVENT | CTRL_SHUTDOWN_EVENT
        ) {
            Self::wait_for_exit();
        }
        true.into()
    }

    /// Parks the thread until the process ends.
    fn wait_for_exit() -> ! {
        loop {
            thread::park();
        }
    }
}

/// The security descriptor whose DACL, protected from inheritance, lets the user alone in, with
/// its one entry reaching as `reach` says, built with the other on the first ask (`USER_ONLY`).
fn user_only(reach: Reach) -> io::Result<&'static [u64]> {
    let built = if let Some(built) = USER_ONLY.get() {
        built
    } else {
        let user = user_sid()?;
        let owned = |flags: &str| descriptor_words(&format!("D:P(A;{flags};FA;;;{user})"));
        let both = [owned("")?, owned("OICI")?];
        USER_ONLY.get_or_init(|| both)
    };
    Ok(match reach {
        Reach::Object => &built[0],
        Reach::Children => &built[1],
    })
}

/// The bytes of the self-relative descriptor that `sddl` spells, in words.
fn descriptor_words(sddl: &str) -> io::Result<Box<[u64]>> {
    let descriptor = descriptor(sddl)?;
    let pointer = PSECURITY_DESCRIPTOR(descriptor.0);
    // SAFETY: a valid descriptor the call above made.
    let length = unsafe { GetSecurityDescriptorLength(pointer) };
    let length = usize::try_from(length).expect("a descriptor's length fits memory");
    let mut words = vec![0_u64; length.div_ceil(8)].into_boxed_slice();
    // SAFETY: `length` bytes of the descriptor, which lives through the copy, into words of at
    // least as many bytes, which do not overlap it.
    unsafe {
        ptr::copy_nonoverlapping(
            descriptor.0.cast::<u8>(),
            words.as_mut_ptr().cast::<u8>(),
            length,
        );
    }
    Ok(words)
}

/// The security descriptor that `sddl` spells.
fn descriptor(sddl: &str) -> io::Result<Owned<HLOCAL>> {
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: a text that lives through the call, and a valid out pointer; no size is asked for.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            &HSTRING::from(sddl),
            SDDL_REVISION_1,
            &raw mut descriptor,
            None,
        )
    }
    .map_err(io_error)?;
    // SAFETY: the descriptor the call allocated, which this alone frees.
    Ok(unsafe { Owned::new(HLOCAL(descriptor.0)) })
}

/// Security attributes that give an object `descriptor`, the words of a self-relative descriptor
/// that live as long as the process; a creation reads it and writes none of it.
fn attributes(descriptor: &'static [u64]) -> SECURITY_ATTRIBUTES {
    SECURITY_ATTRIBUTES {
        nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>())
            .expect("the attributes' size fits its field"),
        lpSecurityDescriptor: descriptor.as_ptr().cast_mut().cast(),
        bInheritHandle: false.into(),
    }
}

/// `path` as Win32 takes it: absolute, and in its verbatim form when long, as std passes it.
fn wide(path: &Path) -> io::Result<HSTRING> {
    let units = |text: &str| text.encode_utf16().collect::<Vec<u16>>();
    let mut text: Vec<u16> = path::absolute(path)?.as_os_str().encode_wide().collect();
    let (verbatim, device, share) = (units(r"\\?\"), units(r"\\.\"), units(r"\\"));
    if text.len() >= LONG && !text.starts_with(&verbatim) && !text.starts_with(&device) {
        text = match text.strip_prefix(share.as_slice()) {
            Some(rest) => units(r"\\?\UNC\")
                .into_iter()
                .chain(rest.iter().copied())
                .collect(),
            None => verbatim.into_iter().chain(text).collect(),
        };
    }
    Ok(HSTRING::from_wide(&text))
}

/// The SID of the user this process runs as, as text: `S-1-5-21-…`.
fn user_sid() -> io::Result<String> {
    let mut token = HANDLE::default();
    // SAFETY: the pseudo-handle of this process, and a valid out pointer.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token) }
        .map_err(io_error)?;
    // SAFETY: a handle the call opened, which nothing else owns.
    let token = unsafe { Owned::new(token) };
    let mut length = 0;
    // SAFETY: a query of the size alone, with no buffer: it fails, and gives the size.
    let sized = unsafe { GetTokenInformation(*token, TokenUser, None, 0, &raw mut length) };
    debug_assert!(sized.is_err(), "a size query fails");
    // In words of 8 bytes, so the `TOKEN_USER` at its start is aligned.
    let words = usize::try_from(length)
        .expect("a token's user fits memory")
        .div_ceil(8);
    let mut buffer = vec![0_u64; words];
    // SAFETY: a buffer of at least `length` bytes, and a valid out pointer.
    unsafe {
        GetTokenInformation(
            *token,
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            length,
            &raw mut length,
        )
    }
    .map_err(io_error)?;
    // SAFETY: the call wrote a `TOKEN_USER` at the buffer's start, whose SID lies in the buffer,
    // which lives through the use.
    let user = unsafe { &*buffer.as_ptr().cast::<TOKEN_USER>() };
    sid_text(user.User.Sid)
}

/// The text of `sid`, a SID that lives through the call.
fn sid_text(sid: PSID) -> io::Result<String> {
    let mut text = PWSTR::null();
    // SAFETY: a valid SID and a valid out pointer.
    unsafe { ConvertSidToStringSidW(sid, &raw mut text) }.map_err(io_error)?;
    // SAFETY: the text the call allocated, which this alone frees, as the function ends.
    let _owned = unsafe { Owned::new(HLOCAL(text.0.cast())) };
    // SAFETY: a text that ends in a nul, which lives until `_owned` drops.
    unsafe { text.to_string() }.map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

/// The account `sid` names, as `DOMAIN\name`, or `text`, its SID's text, when it names none this
/// machine knows.
fn account(sid: PSID, text: &str) -> String {
    let (mut name, mut domain) = ([0_u16; 256], [0_u16; 256]);
    let (mut name_length, mut domain_length) = (256_u32, 256_u32);
    let mut kind = SID_NAME_USE::default();
    // SAFETY: a valid SID, and buffers of the lengths given.
    let found = unsafe {
        LookupAccountSidW(
            None,
            sid,
            Some(PWSTR(name.as_mut_ptr())),
            &raw mut name_length,
            Some(PWSTR(domain.as_mut_ptr())),
            &raw mut domain_length,
            &raw mut kind,
        )
    };
    if found.is_err() {
        return text.to_owned();
    }
    let read = |units: &[u16], length: u32| {
        let length = usize::try_from(length).expect("a name fits memory");
        String::from_utf16_lossy(&units[..length.min(units.len())])
    };
    let (name, domain) = (read(&name, name_length), read(&domain, domain_length));
    if domain.is_empty() {
        name
    } else {
        format!("{domain}\\{name}")
    }
}

/// `error` as std's `io::Error`, with the Win32 code its HRESULT wraps, so std gives it its kind,
/// `AlreadyExists` as an example; the crate's own conversion keeps the HRESULT, whose kind std
/// does not know.
fn io_error(error: Error) -> io::Error {
    match WIN32_ERROR::from_error(&error) {
        Some(code) => io::Error::from_raw_os_error(code.0.cast_signed()),
        None => io::Error::other(error),
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use std::os::windows::fs::{symlink_dir, symlink_file};
    use std::os::windows::process::CommandExt;
    use std::path::Path;
    use std::process::Command;
    use std::{io, ptr};

    use windows::Win32::Foundation::HLOCAL;
    use windows::Win32::Security::Authorization::{
        GetNamedSecurityInfoW, SE_FILE_OBJECT, SetNamedSecurityInfoW,
    };
    use windows::Win32::Security::{
        DACL_SECURITY_INFORMATION, GetSecurityDescriptorDacl, OWNER_SECURITY_INFORMATION,
        PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
    };
    use windows::Win32::System::Console::{CTRL_BREAK_EVENT, GenerateConsoleCtrlEvent};
    use windows::Win32::System::Threading::CREATE_NEW_PROCESS_GROUP;
    use windows::core::{BOOL, Owned};

    use crate::os::{Native, descriptor, io_error, user_sid, wide};

    impl Native {
        pub(crate) fn ignore_terminal(command: &mut Command) {
            command.creation_flags(CREATE_NEW_PROCESS_GROUP.0);
        }

        /// A child of a process group of its own leads it, so its id is the group's.
        pub(crate) fn stop(child: u32) -> io::Result<()> {
            // SAFETY: an event to a process group by its id, which touches no memory.
            unsafe { GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, child) }.map_err(io_error)
        }

        pub(crate) fn expose(path: &Path) -> io::Result<()> {
            let user = user_sid()?;
            let descriptor = descriptor(&format!("D:P(A;;FA;;;{user})(A;;FR;;;BU)"))?;
            let (mut present, mut defaulted) = (BOOL::default(), BOOL::default());
            let mut dacl = ptr::null_mut();
            // SAFETY: a descriptor that lives through the use of its DACL, and valid out
            // pointers.
            unsafe {
                GetSecurityDescriptorDacl(
                    PSECURITY_DESCRIPTOR(descriptor.0),
                    &raw mut present,
                    &raw mut dacl,
                    &raw mut defaulted,
                )
            }
            .map_err(io_error)?;
            let path = wide(path)?;
            // SAFETY: a path that lives through the call, and the DACL that `descriptor` holds.
            let set = unsafe {
                SetNamedSecurityInfoW(
                    &path,
                    SE_FILE_OBJECT,
                    DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                    None,
                    None,
                    Some(dacl),
                    None,
                )
            };
            drop(descriptor);
            set.ok().map_err(io_error)
        }

        pub(crate) fn link_file(target: &Path, link: &Path) -> io::Result<()> {
            symlink_file(target, link)
        }

        pub(crate) fn link_dir(target: &Path, link: &Path) -> io::Result<()> {
            symlink_dir(target, link)
        }

        /// Windows names no pipe in the file system, so a path holds none.
        #[expect(
            clippy::unnecessary_wraps,
            reason = "the one form of every OS's make, which Unix's `mkfifo` can fail"
        )]
        pub(crate) const fn make_pipe(_: &Path) -> io::Result<bool> {
            Ok(false)
        }

        /// A test makes no socket's file on Windows, whose open of one it does not read.
        #[expect(
            clippy::unnecessary_wraps,
            reason = "the one form of every OS's make, which Unix's bind can fail"
        )]
        pub(crate) const fn make_socket(_: &Path) -> io::Result<bool> {
            Ok(false)
        }

        pub(crate) fn exposure_at(path: &Path) -> io::Result<Option<String>> {
            let path = wide(path)?;
            let mut owner = PSID::default();
            let mut dacl = ptr::null_mut();
            let mut descriptor = PSECURITY_DESCRIPTOR::default();
            // SAFETY: a path that lives through the call, and valid out pointers.
            unsafe {
                GetNamedSecurityInfoW(
                    &path,
                    SE_FILE_OBJECT,
                    OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
                    Some(&raw mut owner),
                    None,
                    Some(&raw mut dacl),
                    None,
                    &raw mut descriptor,
                )
            }
            .ok()
            .map_err(io_error)?;
            // SAFETY: the descriptor the call allocated, which this alone frees, as the function
            // ends.
            let _descriptor = unsafe { Owned::new(HLOCAL(descriptor.0)) };
            Self::exposed(owner, dacl)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::os::windows::io::AsRawHandle;
    use std::path::Path;
    use std::process::{Command, Stdio};

    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::Threading::{
        GetCurrentProcess, GetPriorityClass, IDLE_PRIORITY_CLASS,
    };

    use super::{Reach, user_only};
    use crate::background::Background;
    use crate::debug_split::{MoveBy, SplitMove};
    use crate::os::Native;

    /// A background process starts in the idle class, which each process it starts inherits,
    /// where a process of the same command started plainly runs in the test's own class, normal
    /// in a run of normal priority.
    #[test]
    fn a_background_process_starts_in_the_idle_class() {
        let class = |background: bool| {
            // `cmd` waits on its open input, so its class is read while it runs.
            let mut command = Command::new("cmd");
            command.stdin(Stdio::piped()).stdout(Stdio::null());
            if background {
                Background::set(&mut command);
            }
            let mut child = command.spawn().unwrap();
            // SAFETY: the handle is the running child's, which `child` keeps open.
            let class = unsafe { GetPriorityClass(HANDLE(child.as_raw_handle())) };
            child.kill().unwrap();
            child.wait().unwrap();
            class
        };
        // SAFETY: the current process's pseudo handle is always valid.
        let own = unsafe { GetPriorityClass(GetCurrentProcess()) };
        assert_eq!(class(true), IDLE_PRIORITY_CLASS.0);
        assert_eq!(class(false), own);
    }

    /// Each reach's descriptor is built once a process: a second ask reads the same words, and
    /// the two reaches hold two descriptors, the directory's of an entry its children inherit.
    #[test]
    fn the_owner_only_descriptors_are_built_once_a_process() {
        let [object, children] =
            [Reach::Object, Reach::Children].map(|reach| user_only(reach).unwrap());
        assert_eq!(user_only(Reach::Object).unwrap().as_ptr(), object.as_ptr());
        assert_eq!(
            user_only(Reach::Children).unwrap().as_ptr(),
            children.as_ptr()
        );
        assert_ne!(object, children);
    }

    #[test]
    fn a_release_binary_and_its_pdb_are_copied_beside_each_other() {
        assert!(Native::DEBUG_BUILD_VARS.is_empty());
        let copy = |makes, from: &str, to: &str| SplitMove {
            makes,
            by: MoveBy::Copy {
                from: from.into(),
                to: to.into(),
            },
        };
        assert_eq!(
            Native::debug_moves("my-app", Path::new(r"t\release\my-app.exe"), Path::new("p")),
            [
                copy("binary", r"t\release\my-app.exe", r"p\my-app.exe"),
                copy("debug", r"t\release\my_app.pdb", r"p\my_app.pdb"),
            ]
        );
    }
}
