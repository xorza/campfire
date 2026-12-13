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
    assert_eq!(Native::DEBUG_BUILD_VARS.len(), 1);
    assert_eq!(
        moves,
        [
            tool("strip", "strip", &["-S", "-o", "p/app", "t/release/app"]),
            tool("debug", "ditto", &["t/release/app.dSYM", "p/app.dSYM"]),
        ]
    );
}

/// A routing message of `flags` with the addresses of `addresses`, each its bit and its bytes,
/// as the kernel writes one.
fn message(flags: i32, addresses: &[(i32, Vec<u8>)]) -> Vec<u8> {
    let header = size_of::<rt_msghdr>();
    let mut message = vec![0; header];
    message[VERSION] = u8::try_from(RTM_VERSION).unwrap();
    message[FLAGS..FLAGS + 4].copy_from_slice(&flags.to_ne_bytes());
    let addrs = addresses
        .iter()
        .fold(0_i32, |addrs, (index, _)| addrs | (1 << index));
    message[ADDRS..ADDRS + 4].copy_from_slice(&addrs.to_ne_bytes());
    for (_, address) in addresses {
        let padded = if address.is_empty() {
            4
        } else {
            address.len().next_multiple_of(4)
        };
        let at = message.len();
        message.resize(at + padded, 0);
        message[at..at + address.len()].copy_from_slice(address);
    }
    let len = u16::try_from(message.len()).unwrap();
    message[MSGLEN..MSGLEN + 2].copy_from_slice(&len.to_ne_bytes());
    message
}

/// A `sockaddr_in` of `address`.
fn sockaddr(address: [u8; 4]) -> Vec<u8> {
    let mut bytes = vec![16, u8::try_from(AF_INET).unwrap(), 0, 0];
    bytes.extend(address);
    bytes.extend([0; 8]);
    bytes
}

#[test]
fn the_default_gateway_is_the_unscoped_default_route_else_the_first_scoped() {
    let through = RTF_UP | RTF_GATEWAY;
    let default = |flags: i32, gateway: [u8; 4], mask: Vec<u8>| {
        message(
            flags,
            &[
                (RTAX_DST, sockaddr([0; 4])),
                (RTAX_GATEWAY, sockaddr(gateway)),
                (RTAX_NETMASK, mask),
            ],
        )
    };
    // A subnet's route, a scoped default by 10.0.0.1, a default route down, then the primary
    // by 192.168.0.1, its mask of no byte.
    let subnet = message(
        through,
        &[
            (RTAX_DST, sockaddr([192, 168, 0, 0])),
            (RTAX_GATEWAY, sockaddr([192, 168, 0, 9])),
            (RTAX_NETMASK, vec![7, 0, 0, 0, 255, 255, 255]),
        ],
    );
    let scoped = default(through | RTF_IFSCOPE, [10, 0, 0, 1], Vec::new());
    let down = default(RTF_GATEWAY, [10, 0, 0, 2], Vec::new());
    let primary = default(through, [192, 168, 0, 1], Vec::new());
    let dump = [subnet.clone(), scoped.clone(), down.clone(), primary].concat();
    assert_eq!(
        Native::gateway_in(&dump),
        Some(Ipv4Addr::new(192, 168, 0, 1))
    );
    // With no unscoped one, the scoped; with a mask of a bit, none; in no table, none.
    assert_eq!(
        Native::gateway_in(&[subnet.clone(), scoped, down].concat()),
        Some(Ipv4Addr::new(10, 0, 0, 1))
    );
    let masked = default(through, [192, 168, 0, 1], vec![5, 0, 0, 0, 128]);
    assert_eq!(Native::gateway_in(&[subnet, masked].concat()), None);
    assert_eq!(Native::gateway_in(&[]), None);
}

/// A background process runs at nice 19, and so does the process it starts, where a process of
/// the same command started plainly runs at the test's own nice, 0 in a run of normal priority.
#[test]
fn a_background_process_and_each_it_starts_run_at_nice_19() {
    let nice = |background: bool| {
        // The inner shell is the outer one's child; `; true` keeps the outer from replacing
        // itself with it.
        let mut command = Command::new("sh");
        command.args(["-c", "sh -c 'ps -o nice= -p $$'; true"]);
        if background {
            Background::set(&mut command);
        }
        let output = command.output().unwrap();
        assert!(output.status.success());
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    };
    // SAFETY: `getpriority` of the calling process takes no pointer.
    let own = unsafe { libc::getpriority(libc::PRIO_PROCESS, 0) };
    assert_eq!(nice(true), "19");
    assert_eq!(nice(false), own.to_string());
}
