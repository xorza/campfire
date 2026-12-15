use std::process::Command;

use crate::background::Background;

use super::*;

#[test]
fn a_release_binary_gives_its_debug_info_to_the_file_its_os_reads() {
    let moves = Native::debug_moves("app", Path::new("t/release/app"), Path::new("p"));
    let tool = |makes, program, args: &[&str]| SplitMove {
        makes,
        by: MoveBy::Tool {
            program,
            args: args.iter().map(Into::into).collect(),
        },
    };
    assert!(Native::DEBUG_BUILD_VARS.is_empty());
    assert_eq!(
        moves,
        [
            tool(
                "debug",
                "objcopy",
                &["--only-keep-debug", "t/release/app", "p/app.debug"]
            ),
            tool(
                "strip",
                "objcopy",
                &[
                    "--strip-debug",
                    "--add-gnu-debuglink=p/app.debug",
                    "t/release/app",
                    "p/app"
                ]
            ),
        ]
    );
}

#[test]
fn the_default_gateway_is_the_lowest_metrics_default_route() {
    // Linux's table: a route of a subnet, a default route of metric 600 by 10.0.0.1, one of 100
    // by 192.168.0.1, one of 100 by 192.168.0.2 after it, one down, and one of no gateway flag.
    // Each address is the kernel's hex of it in host order: 0x0100A8C0 is C0 A8 00 01 on a
    // little-endian host, as every target the engine runs on, 192.168.0.1.
    let header =
        "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT";
    let route = |gateway: &str, flags: &str, metric: u32, destination: &str, mask: &str| {
        format!("eth0\t{destination}\t{gateway}\t{flags}\t0\t0\t{metric}\t{mask}\t0\t0\t0")
    };
    let lines = [
        header.to_owned(),
        route("00000000", "0001", 0, "0000A8C0", "00FFFFFF"),
        route("0100000A", "0003", 600, "00000000", "00000000"),
        route("0100A8C0", "0003", 100, "00000000", "00000000"),
        route("0200A8C0", "0003", 100, "00000000", "00000000"),
        route("0300A8C0", "0002", 50, "00000000", "00000000"),
        route("0400A8C0", "0001", 50, "00000000", "00000000"),
        "eth1\tbroken".to_owned(),
    ];
    let table = lines.join("\n");
    assert_eq!(
        Native::gateway_of(&table),
        Some(Ipv4Addr::new(192, 168, 0, 1))
    );
    // With the two of metric 100 gone, the one of 600 is the default; with none, there is none,
    // nor in an empty table.
    let without: Vec<&str> = (lines.iter().map(String::as_str))
        .filter(|line| !line.contains("\t100\t"))
        .collect();
    assert_eq!(
        Native::gateway_of(&without.join("\n")),
        Some(Ipv4Addr::new(10, 0, 0, 1))
    );
    assert_eq!(Native::gateway_of(&lines[..2].join("\n")), None);
    assert_eq!(Native::gateway_of(""), None);
}

/// The available memory is `MemAvailable`'s KiB as bytes, whatever line stands before it; a
/// count of no such line, as an old kernel's, or of a line that does not read, gives none.
#[test]
fn the_available_memory_is_meminfos_line_in_bytes() {
    let count =
        "MemTotal:       65536000 kB\nMemFree:         1024 kB\nMemAvailable:   52428800 kB\n";
    assert_eq!(Native::available_of(count), Some(52_428_800 * 1024));
    assert_eq!(Native::available_of("MemTotal:       65536000 kB\n"), None);
    assert_eq!(Native::available_of("MemAvailable:   lots kB\n"), None);
    assert_eq!(Native::available_of("MemAvailable:   12\n"), None);
}

/// The storage's bytes are `io`'s `read_bytes` and `write_bytes`, not the `rchar` and `wchar`
/// that count the page cache's reads too, nor `cancelled_write_bytes`, whose name ends the same;
/// an `io` short of either gives an error.
#[test]
fn the_storage_bytes_are_ios_read_and_write_bytes() {
    let io = "rchar: 900\nwchar: 800\nsyscr: 7\nsyscw: 6\nread_bytes: 4096\nwrite_bytes: 8192\n\
              cancelled_write_bytes: 512\n";
    assert_eq!(
        Native::storage_of(io).unwrap(),
        StorageBytes {
            read: 4096,
            written: 8192
        }
    );
    assert!(Native::storage_of("rchar: 900\nread_bytes: 4096\n").is_err());
    assert!(Native::storage_of("read_bytes: 4096\nwrite_bytes: lots\n").is_err());
}

/// A background process runs at `SCHED_IDLE`, 5, and so does the process it starts, where a
/// process of the same command started plainly runs at the test's own policy, `SCHED_OTHER`, 0,
/// in a run of normal priority.
#[test]
fn a_background_process_and_each_it_starts_run_idle() {
    // The fields after the name's closing parenthesis start at the third, the state, and the
    // policy is the 41st.
    let policy_of = |stat: &str| {
        let fields = stat.rsplit_once(')').unwrap().1;
        fields.split_whitespace().nth(41 - 3).unwrap().to_owned()
    };
    let policy = |background: bool| {
        // `; true` keeps the shell from replacing itself with `cat`, so `cat` is its child.
        let mut command = Command::new("sh");
        command.args(["-c", "cat /proc/self/stat; true"]);
        if background {
            Background::set(&mut command);
        }
        let output = command.output().unwrap();
        assert!(output.status.success());
        policy_of(&String::from_utf8(output.stdout).unwrap())
    };
    let own = policy_of(&std::fs::read_to_string("/proc/self/stat").unwrap());
    assert_eq!(policy(true), libc::SCHED_IDLE.to_string());
    assert_eq!(policy(false), own);
}
