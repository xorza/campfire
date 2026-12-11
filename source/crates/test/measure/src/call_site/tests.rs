use std::path::Path;

use crate::call_site::CallSite;

/// A file lies in a crate at a path whatever the crate's version or commit: the directory before
/// the path is the crate's name, a dash and a version, or a git checkout's commit in its
/// repository's directory, and no other crate's whose name starts or ends as its does, and the
/// path is the file's whole path inside it.
#[test]
fn a_file_lies_in_any_version_of_its_crate_and_in_no_other() {
    let registry = "/home/a/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f";
    let cases = [
        ("bevy_replicon-0.45.11/src/client.rs", true),
        ("bevy_replicon-1.0.0-rc.2/src/client.rs", true),
        // Another crate, whose name only starts as this one's does, or ends as it does.
        ("bevy_replicon_renet-0.45.11/src/client.rs", false),
        ("bevy_replicon-renet-0.45.11/src/client.rs", false),
        ("my_bevy_replicon-0.45.11/src/client.rs", false),
        // No version, and a file deeper or elsewhere in the crate.
        ("bevy_replicon/src/client.rs", false),
        ("bevy_replicon-0.45.11/src/shared/client.rs", false),
        ("bevy_replicon-0.45.11/src/server.rs", false),
        ("bevy_replicon-0.45.11/tests/src/client.rs", false),
    ];
    for (file, lies) in cases {
        let file = format!("{registry}/{file}");
        assert_eq!(
            CallSite::lies_in(Path::new(&file), "bevy_replicon", "src/client.rs"),
            lies,
            "{file}"
        );
    }
    // A git dependency's checkout: the repository's directory, `name` and a hash, then the
    // commit's; not one outside `checkouts`, nor one whose hash or commit is not hex.
    let git = "/home/a/.cargo/git";
    let cases = [
        (
            "checkouts/bevy_replicon-5d1f6e0c9a7b2e41/f852233/src/client.rs",
            true,
        ),
        (
            "checkouts/bevy_replicon_renet-5d1f6e0c9a7b2e41/f852233/src/client.rs",
            false,
        ),
        (
            "checkouts/bevy_replicon-5d1f6e0c9a7b2e41/main/src/client.rs",
            false,
        ),
        (
            "checkouts/bevy_replicon-not-a-hash/f852233/src/client.rs",
            false,
        ),
        (
            "db/bevy_replicon-5d1f6e0c9a7b2e41/f852233/src/client.rs",
            false,
        ),
    ];
    for (file, lies) in cases {
        let file = format!("{git}/{file}");
        assert_eq!(
            CallSite::lies_in(Path::new(&file), "bevy_replicon", "src/client.rs"),
            lies,
            "{file}"
        );
    }
    // A path with no directory before it names no crate.
    assert!(!CallSite::lies_in(
        Path::new("src/client.rs"),
        "bevy_replicon",
        "src/client.rs"
    ));
}
