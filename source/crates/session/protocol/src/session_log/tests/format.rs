//! A log file is read by the format its tag names: a format that changes under the same
//! `LOG_TAG` would read an older file's bytes as other values. Each tag pins the file of
//! `minimal`, which holds every kind of byte a log file holds, and no tag's file is written again.

use std::env;
use std::path::{Path, PathBuf};

use campfire_store::internals::PinnedFile;
use campfire_store::{DirEntries, EntryKind, InputFile};

use super::*;

/// The most bytes a pinned file may hold: `minimal` takes 3,627.
const MAX_LEN: usize = 1 << 16;

fn pinned_dir() -> PathBuf {
    PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/golden/session-log"
    ))
}

/// The name of the file that pins `tag`: its last part, as `v3.log`.
fn file_name(tag: &[u8]) -> String {
    let version = tag.rsplit(|&byte| byte == b'/').next().unwrap();
    format!("{}.log", str::from_utf8(version).unwrap())
}

/// Reads each file of `dir` but `current`, and asserts the decode refuses it as no log.
fn assert_older_refused(dir: &Path, current: &str) {
    for entry in DirEntries::read(dir).unwrap() {
        assert_eq!(entry.kind, EntryKind::File, "{:?} is a file", entry.name);
        if entry.name == current {
            continue;
        }
        let bytes = InputFile::read(&dir.join(&entry.name), MAX_LEN).unwrap();
        assert_eq!(
            SessionLog::decode(&bytes).err(),
            Some(LogError::NotLog),
            "{:?}, of another tag, is refused as no log",
            entry.name
        );
    }
}

#[test]
fn a_log_format_changes_only_with_its_tag() {
    let dir = pinned_dir();
    let name = file_name(LOG_TAG);
    let path = dir.join(&name);
    let now = encoded(&minimal());
    match InputFile::read_if_present(&path, MAX_LEN).unwrap() {
        Some(pinned) => assert!(
            pinned == now,
            "the bytes of {name} changed: a change of the format raises `LOG_TAG`; a change of \
             `minimal` alone removes {name}, then writes it again with CAMPFIRE_BLESS=1"
        ),
        None => assert!(
            PinnedFile::new(&path).bless(&now).unwrap(),
            "no file pins {name}: write it with CAMPFIRE_BLESS=1"
        ),
    }
    assert_older_refused(&dir, &name);
}

#[test]
fn a_pinned_file_is_named_by_its_tags_version() {
    assert_eq!(file_name(b"campfire/session-log/v3"), "v3.log");
    assert_eq!(file_name(b"campfire/session-log/v13"), "v13.log");
}

#[test]
fn each_server_input_starts_with_its_tag_and_a_leave_holds_its_codes() {
    // The tags the specification's table gives: a bot's commands 0, a join 1, a renewal 2, a
    // leave 3, a link come 4 and gone 5.
    let player_slot = PlayerSlot::new(7);
    let leave = |reason, becomes| ServerInput::Leave {
        player_slot,
        reason,
        becomes,
    };
    let inputs = [
        ServerInput::Bot {
            player_slot,
            payload: b"x",
        },
        ServerInput::Join {
            player_slot,
            delegation: delegation(0),
        },
        ServerInput::Renew {
            player_slot,
            delegation: delegation(0),
        },
        leave(LeaveReason::Asked, AfterLeave::Reserve),
        ServerInput::Connected { player_slot },
        ServerInput::Disconnected { player_slot },
    ];
    let encoded = |input: &ServerInput<'_>| {
        let mut out = Vec::new();
        input.encode(&mut out);
        out
    };
    for (tag, input) in (0..).zip(&inputs) {
        let bytes = encoded(input);
        assert_eq!(bytes[..2], [tag, 7], "{input:?}");
    }
    // A bot's payload as its length and its bytes; a leave's reason, asked 0 or grace 1, then
    // what its player slot becomes: reserved 0, a bot 1 or open 2.
    assert_eq!(encoded(&inputs[0]), [0, 7, 1, b'x']);
    assert_eq!(encoded(&inputs[3]), [3, 7, 0, 0]);
    assert_eq!(
        encoded(&leave(LeaveReason::Grace, AfterLeave::Bot)),
        [3, 7, 1, 1]
    );
    assert_eq!(
        encoded(&leave(LeaveReason::Grace, AfterLeave::Open)),
        [3, 7, 1, 2]
    );
    assert_eq!(encoded(&inputs[4]), [4, 7]);
    assert_eq!(encoded(&inputs[5]), [5, 7]);
}
