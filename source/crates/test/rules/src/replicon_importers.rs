use crate::examined::Examined;
use crate::workspace::{Crate, Workspace};

/// The crates that may depend on `bevy_replicon`, each with what it takes of it: the stack built
/// on its replication, and the session's filter of what each client sees, Replicon's extension
/// point for an app (11-net-stack/replication.md, Replicon stays, and its importers are a list).
const REPLICON_IMPORTERS: [(&str, &str); 8] = [
    (
        "campfire-net-despawns",
        "`Remote`, the mark of a replicated entity",
    ),
    (
        "campfire-net-interpolation",
        "the confirmed history, the diffs and the storage it interpolates",
    ),
    (
        "campfire-net-messages",
        "`Replicated` and the server's entity map that messages name",
    ),
    (
        "campfire-net-prediction",
        "the confirmed history, the diffs, the markers and the write context it predicts by",
    ),
    (
        "campfire-net-replication",
        "the server and the client it runs on the stack, their channels and rules",
    ),
    (
        "campfire-net-stack",
        "in its tests, the registries and the client map its plugins fill",
    ),
    (
        "campfire-session",
        "its `VisibilityFilter` and the registries its state's writes go through",
    ),
    (
        "campfire-net-harness",
        "in its tests, the history and the marks its scenarios read",
    ),
];

/// Whether `krate` depends on `bevy_replicon`, by any kind of dependency.
fn imports_replicon(krate: &Crate) -> bool {
    let manifest = &krate.manifest;
    (manifest.dependencies().chain(manifest.dev_dependencies()))
        .any(|(name, _)| name == "bevy_replicon")
}

/// Each crate of `crates` that depends on `bevy_replicon` and is no listed importer.
fn replicon_strangers(crates: &[Crate]) -> Vec<String> {
    (crates.iter())
        .filter(|krate| imports_replicon(krate))
        .filter(|krate| {
            !REPLICON_IMPORTERS
                .iter()
                .any(|(name, _)| *name == krate.name)
        })
        .map(|krate| krate.name.clone())
        .collect()
}

pub(crate) fn only_the_listed_crates_import_replicon(workspace: &Workspace) -> Examined {
    assert_eq!(replicon_strangers(workspace.crates()), Vec::<String>::new());
    for (name, _) in REPLICON_IMPORTERS {
        let named = workspace.crates().iter().find(|krate| krate.name == name);
        assert!(
            named.is_some_and(imports_replicon),
            "{name}, a listed importer of Replicon, depends on it"
        );
    }
    Examined(workspace.crates().len())
}

#[test]
fn a_ninth_importer_of_replicon_is_found() {
    let manifest = |dependency| {
        format!("[package]\nname = \"x\"\n\n[{dependency}]\nbevy_replicon.workspace = true\n")
    };
    let crates = [
        Crate::sample("campfire-net-stack", &manifest("dependencies")),
        Crate::sample("campfire-client", &manifest("dependencies")),
        Crate::sample("campfire-host", &manifest("dev-dependencies")),
        Crate::sample("campfire-server", "[package]\nname = \"x\"\n"),
    ];
    assert_eq!(
        replicon_strangers(&crates),
        ["campfire-client", "campfire-host"]
    );
}
