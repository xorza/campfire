use crate::examined::Examined;
use crate::manifest::WorkspaceManifest;
use crate::workspace::Workspace;

/// A patch the workspace keeps: a crate of a registry taken from a commit, and the release that
/// ends it, as a patch is a fork the workspace carries until upstream holds its change.
#[derive(Debug)]
struct Patch {
    registry: &'static str,
    name: &'static str,
    git: &'static str,
    rev: &'static str,
    /// The release whose change ends the patch.
    ends: &'static str,
}

/// Every patch of the workspace's `[patch]` table (11-net-stack/replication.md, Replicon's own
/// refusal counts a fault).
const PATCHES: [Patch; 1] = [Patch {
    registry: "crates-io",
    name: "bevy_replicon",
    git: "https://github.com/xorza/bevy_replicon",
    rev: "39ec0a230c7c730436b5afbccd1aaad8840c06dd",
    ends: "the first release past 0.45.11 whose replication messages fail by a `ReplicationError`",
}];

/// Each patch of `root` that `PATCHES` does not name at its commit, and each of `PATCHES` that
/// `root` does not hold.
fn unlisted_patches(root: &WorkspaceManifest, listed: &[Patch]) -> Vec<String> {
    let held: Vec<String> = (root.patches())
        .map(|(registry, name, source)| format!("{registry} {name} {}#{}", source.git, source.rev))
        .collect();
    let named: Vec<String> = (listed.iter())
        .inspect(|patch| assert!(!patch.ends.is_empty(), "a patch names its end"))
        .map(|patch| {
            format!(
                "{} {} {}#{}",
                patch.registry, patch.name, patch.git, patch.rev
            )
        })
        .collect();
    let unlisted = held.iter().filter(|patch| !named.contains(patch));
    let gone = named.iter().filter(|patch| !held.contains(patch));
    unlisted.chain(gone).cloned().collect()
}

pub(crate) fn the_patch_table_holds_the_listed_patches_alone(workspace: &Workspace) -> Examined {
    assert_eq!(
        unlisted_patches(workspace.root(), &PATCHES),
        Vec::<String>::new()
    );
    Examined(workspace.root().patches().count())
}

#[test]
fn a_patch_out_of_the_list_is_found() {
    let root = WorkspaceManifest::parse(concat!(
        "[workspace]\n\n[patch.crates-io]\n",
        "a = { git = \"https://a\", rev = \"1\" }\n",
        "b = { git = \"https://b\", rev = \"2\" }\n",
    ));
    let listed = |name, rev| Patch {
        registry: "crates-io",
        name,
        git: if name == "a" {
            "https://a"
        } else {
            "https://c"
        },
        rev,
        ends: "a release",
    };
    // `a` at its commit is listed, `b` is not, and `c` is listed but not held.
    assert_eq!(
        unlisted_patches(&root, &[listed("a", "1"), listed("c", "3")]),
        ["crates-io b https://b#2", "crates-io c https://c#3"]
    );
    // `a` at another commit is a patch the list does not name.
    assert_eq!(
        unlisted_patches(&root, &[listed("a", "9")])[0],
        "crates-io a https://a#1"
    );
}
