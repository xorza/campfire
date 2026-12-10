use std::collections::{BTreeMap, BTreeSet};
use std::panic;

use crate::bans::{PROXIES, foreign_names};
use crate::cfg_condition::CfgCondition;
use crate::manifest::{CargoConfig, CargoManifest, CrateKind, WorkspaceManifest};
use crate::named_crates::NamedCrates;
use crate::parsed_code::ParsedCode;
use crate::source_file::SourceFile;
use crate::workspace::{
    Crate, DevEdges, Workspace, holder, required_closure, sim_closure, test_build,
};

pub(crate) fn common_and_each_proxy_depend_on_their_listed_crates_alone(workspace: &Workspace) {
    // `common` holds plain values, so it needs serde and its derives, its own derives' crate,
    // the two hashes that make its 32-byte values, SHA-256 and BLAKE3, `zeroize`, which erases
    // a secret as it drops, and `subtle`, which compares two; a proxy reaches only its own group's crates, so its exemption
    // covers no call of another group.
    assert_eq!(
        workspace.crate_at("base/common").dependencies(),
        [
            "blake3",
            "campfire-common-derive",
            "derive_more",
            "serde",
            "sha2",
            "subtle",
            "zeroize"
        ]
    );
    for proxy in &PROXIES {
        assert_eq!(
            workspace.crate_at(proxy.dir).dependencies(),
            proxy.dependencies,
            "{}",
            proxy.dir
        );
    }
}

/// The crates a proxy reaches for the others, by the proxy's directory: the formats through
/// `codec`, the temporary files through `store`, and Bevy's task pools through `app-threads`.
const PROXIED: [(&str, &[&str]); 3] = [
    (
        "base/codec",
        &["base64", "png", "postcard", "serde_json", "toml"],
    ),
    ("base/store", &["tempfile"]),
    ("base/app-threads", &["bevy_tasks"]),
];

pub(crate) fn only_a_proxy_depends_on_the_crates_it_proxies(workspace: &Workspace) {
    // A crate that depends on a proxied crate reaches past its proxy each call the bans' lists do
    // not name, so no crate but its proxy names one, in its dependencies or its tests'.
    let mut reaching = Vec::new();
    for krate in workspace.crates() {
        let names = (krate.manifest.dependencies())
            .chain(krate.manifest.dev_dependencies())
            .map(|(name, _)| name);
        for name in names {
            let proxied = PROXIED.iter().find(|(_, crates)| crates.contains(&name));
            if let Some(&(proxy, _)) = proxied
                && krate.path != format!("crates/{proxy}")
            {
                reaching.push(format!("{}: {name}", krate.path));
            }
        }
    }
    assert_eq!(reaching, Vec::<String>::new());
}

/// The crate of `common`'s derives, which `common` alone names and re-exports, so a caller takes
/// a trait and its derive from one path, as serde re-exports `serde_derive`.
pub(crate) const COMMON_DERIVE: &str = "campfire-common-derive";

pub(crate) fn only_common_names_the_crate_of_its_derives(workspace: &Workspace) {
    let dependents: Vec<&str> = workspace
        .crates()
        .iter()
        .filter(|krate| {
            let mut names = (krate.manifest.dependencies())
                .chain(krate.manifest.dev_dependencies())
                .map(|(name, _)| name);
            krate.name != COMMON_DERIVE && names.any(|name| name == COMMON_DERIVE)
        })
        .map(|krate| krate.name.as_str())
        .collect();
    assert_eq!(dependents, ["campfire-common"]);
    let naming: Vec<String> = workspace
        .sources()
        .iter()
        // `common` re-exports them, and the rules hold the one place it may.
        .filter(|file| {
            let allowed = ["crates/base/common/", "crates/test/rules/"];
            let allowed = allowed.iter().any(|dir| file.path.starts_with(dir));
            !allowed && NamedCrates::names(&file.findings().named.code, COMMON_DERIVE)
        })
        .map(|file| file.path.clone())
        .collect();
    assert_eq!(naming, Vec::<String>::new());
}

pub(crate) fn the_design_marks_built_exactly_the_crates_of_the_workspace_with_their_kinds(
    workspace: &Workspace,
) {
    // The module table (02-engine-core.md, Modules) names each module in its first column, its
    // status in the second and its crate's kind in the third, a dash for a planned one; a built
    // module's crate is `campfire-<module>`, in a directory of `crates/` or `checks/`.
    let design = workspace
        .text("docs/design/02-engine-core.md")
        .expect("the engine's design document");
    let table = design
        .text
        .lines()
        .skip_while(|line| *line != "| Module | Status | Kind | Does |")
        .skip(2)
        .take_while(|line| line.starts_with('|'));
    let mut built: Vec<(String, String)> = Vec::new();
    for row in table {
        let cells: Vec<&str> = row.split('|').map(str::trim).collect();
        match (cells[2], cells[3]) {
            ("built", kind) => {
                let name = format!("campfire-{}", cells[1].trim_matches('`'));
                built.push((name, kind.to_owned()));
            }
            ("planned", "—") => {}
            _ => panic!("{row} gives no status and kind of a module"),
        }
    }
    built.sort_unstable();
    let crates: Vec<(String, String)> = workspace
        .crates()
        .iter()
        .map(|krate| {
            let kind = krate.manifest.kind().map_or("none", CrateKind::name);
            (krate.name.clone(), kind.to_owned())
        })
        .collect();
    assert_eq!(built, crates);
}

/// Whether `name` is a crate of Bevy's engine: each but `bevy_platform`, its platform layer, and
/// `bevy_math`, its math (02-engine-core.md, `bevy_platform` and `bevy_math` are engine-free).
fn is_engine(name: &str) -> bool {
    name.starts_with("bevy") && name != "bevy_platform" && name != "bevy_math"
}

/// What breaks the rule of a crate's kind, by crate (02-engine-core.md, Every crate declares its
/// kind): a crate that names no kind; a problem or IO crate with an engine crate in its required
/// closure, or in its tests' build (02-engine-core.md, A problem crate's test runs no app); a glue
/// crate that requires an IO crate; and a library that requires a test crate.
fn kind_problems(manifests: &[Crate]) -> Vec<String> {
    let kind = |name: &str| {
        manifests
            .iter()
            .find(|krate| krate.name == name)
            .and_then(|krate| krate.manifest.kind())
    };
    let mut problems = Vec::new();
    for Crate { name, manifest, .. } in manifests {
        let Some(own) = manifest.kind() else {
            problems.push(format!("{name} names no kind"));
            continue;
        };
        if matches!(own, CrateKind::Problem | CrateKind::Io) {
            let required = required_closure(manifests, name);
            for other in required.iter().filter(|other| is_engine(other)) {
                problems.push(format!("{name} requires {other}"));
            }
            let tests = test_build(manifests, name, DevEdges::Followed).into_iter();
            for other in tests.filter(|other| is_engine(other) && !required.contains(*other)) {
                problems.push(format!("{name}'s tests build {other}"));
            }
        }
        let library = matches!(
            own,
            CrateKind::Problem | CrateKind::Io | CrateKind::Proxy | CrateKind::Glue
        );
        for other in manifest.required() {
            if own == CrateKind::Glue && kind(other) == Some(CrateKind::Io) {
                problems.push(format!("{name} requires the IO crate {other}"));
            }
            if library && kind(other) == Some(CrateKind::Test) {
                problems.push(format!("{name} requires the test crate {other}"));
            }
        }
    }
    problems
}

pub(crate) fn each_crate_keeps_the_rule_of_its_kind(workspace: &Workspace) {
    let crates = workspace.crates();
    assert_eq!(kind_problems(crates), Vec::<String>::new());
    // A proxy crate is exactly a proxy of the bans, whose dependencies those pin.
    let mut proxies: Vec<&str> = crates
        .iter()
        .filter(|krate| krate.manifest.kind() == Some(CrateKind::Proxy))
        .map(|krate| krate.path.trim_start_matches("crates/"))
        .collect();
    proxies.sort_unstable();
    let mut listed: Vec<&str> = PROXIES.iter().map(|proxy| proxy.dir).collect();
    listed.sort_unstable();
    assert_eq!(proxies, listed);
}

#[test]
fn the_kind_rule_fails_on_what_breaks_it() {
    // Bevy's engine crates are refused, and its platform layer and math are not.
    assert!(is_engine("bevy_ecs") && is_engine("bevy_replicon") && is_engine("bevy"));
    assert!(!is_engine("bevy_platform") && !is_engine("bevy_math") && !is_engine("bytes"));
    // A problem crate whose dependency's dependency is the engine, a glue crate that requires an
    // IO crate, a library that requires a test crate, and a crate with no kind; an optional
    // dependency counts for none, as a feature turns it on. `h`, a problem crate, dev-depends on
    // `d`, a test crate of no engine, and on `i`, one that runs an app.
    let sample = [
        ("a", "problem", "b.workspace = true\n"),
        (
            "b",
            "glue",
            "bevy_ecs.workspace = true\nc.workspace = true\nd = { workspace = true, optional = true }\n",
        ),
        ("c", "io", ""),
        ("d", "test", ""),
        ("e", "problem", "d.workspace = true\nbevy_math.workspace = true\n"),
        ("f", "check", "d.workspace = true\nc.workspace = true\n"),
    ]
    .map(|(name, kind, dependencies)| {
        let text = format!(
            "[package]\nname = \"{name}\"\n\n[package.metadata.campfire]\nkind = \"{kind}\"\n\n[dependencies]\n{dependencies}"
        );
        Crate::sample(name, &text)
    });
    let mut sample = Vec::from(sample);
    sample.push(Crate::sample("g", "[package]\nname = \"g\"\n"));
    sample.push(Crate::sample(
        "h",
        concat!(
            "[package]\nname = \"h\"\n\n[package.metadata.campfire]\nkind = \"problem\"\n\n",
            "[dev-dependencies]\nd.workspace = true\ni.workspace = true\n",
        ),
    ));
    sample.push(Crate::sample(
        "i",
        concat!(
            "[package]\nname = \"i\"\n\n[package.metadata.campfire]\nkind = \"test\"\n\n",
            "[dependencies]\nbevy_app.workspace = true\n",
        ),
    ));
    assert_eq!(
        kind_problems(&sample),
        [
            "a requires bevy_ecs",
            "b requires the IO crate c",
            "e requires the test crate d",
            "g names no kind",
            "h's tests build bevy_app",
        ]
    );
}

/// The crates a sim's match runs on and whose code may read files or log: `store`, the one home
/// of files and threads, and the logs.
const NO_SIM_DEPENDENCY: [&str; 4] = ["campfire-log", "campfire-store", "log", "tracing"];

pub(crate) fn the_sim_reads_no_file_and_logs_nothing_and_the_protocol_reads_no_file(
    workspace: &Workspace,
) {
    // Each crate of the workspace the release's required dependencies reach, the release among
    // them, requires none of the crates that read files or log, so a match runs the same on a
    // server, a client and a verifier, and its tick waits for no disk. An optional dependency is
    // a test build's.
    let manifests = workspace.crates();
    let reached = sim_closure(manifests);
    let mut found = Vec::new();
    for Crate { name, manifest, .. } in manifests
        .iter()
        .filter(|krate| reached.contains(&krate.name))
    {
        for other in manifest.required() {
            if NO_SIM_DEPENDENCY.contains(&other) {
                found.push(format!("{name} requires {other}"));
            }
        }
    }
    found.sort_unstable();
    assert_eq!(found, Vec::<String>::new());
    assert!(reached.contains("campfire-sim") && reached.contains("campfire-script"));
    assert!(!reached.contains("campfire-store"));
    // The protocol writes a log into a sink, which `net` gives over `store`.
    let protocol = workspace.crate_at("session/protocol").dependencies();
    assert!(!protocol.contains(&"campfire-store".to_owned()));
}

pub(crate) fn each_crate_takes_the_workspaces_lints(workspace: &Workspace) {
    let own: Vec<String> = workspace
        .crates()
        .iter()
        .filter(|krate| !krate.manifest.takes_workspace_lints())
        .map(|krate| krate.name.clone())
        .collect();
    assert_eq!(own, Vec::<String>::new());
}

/// Each dependency's version is the workspace table's, and its features its user's: a member names
/// each dependency by `workspace = true` alone, with the features it needs, and the table gives an
/// external dependency its version, no default feature and no feature of its own
/// (02-engine-core.md, One version of each dependency, and features where they are used).
pub(crate) fn a_version_is_the_workspaces_and_a_feature_its_users(workspace: &Workspace) {
    let own: Vec<String> = workspace
        .crates()
        .iter()
        .flat_map(|krate| {
            let manifest = &krate.manifest;
            manifest
                .dependencies()
                .chain(manifest.dev_dependencies())
                .filter(|(_, dependency)| !dependency.inherited)
                .map(|(name, _)| format!("{} {name}", krate.name))
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(own, Vec::<String>::new());
    assert_eq!(workspace.root().shared_features(), Vec::<&str>::new());
}

#[test]
fn a_members_own_dependency_settings_are_not_inherited() {
    // A version, a path or `default-features` of a member's own is not inherited; a feature and
    // `optional` are. The table's dependency with its defaults on, or a feature, shares it.
    let member = CargoManifest::parse(concat!(
        "[package]\nname = \"x\"\n\n[dependencies]\n",
        "a = \"1\"\nb = { workspace = true, default-features = false }\n",
        "c = { workspace = true, path = \"c\" }\n",
        "d = { workspace = true, features = [\"e\"], optional = true }\ne.workspace = true\n",
    ));
    let inherited: Vec<(&str, bool)> = member
        .dependencies()
        .map(|(name, dependency)| (name, dependency.inherited))
        .collect();
    assert_eq!(
        inherited,
        [
            ("a", false),
            ("b", false),
            ("c", false),
            ("d", true),
            ("e", true)
        ]
    );
    let table = WorkspaceManifest::parse(concat!(
        "[workspace.dependencies]\n",
        "a = \"=1\"\nb = { version = \"=1\", default-features = false }\n",
        "c = { version = \"=1\", default-features = false, features = [\"x\"] }\n",
        "d = { path = \"d\" }\n",
    ));
    assert_eq!(table.shared_features(), ["a", "c"]);
}

/// A feature no member's manifest turns on: the dependency, the feature, and why.
const REFUSED_FEATURES: [(&str, &str, &str); 1] =
    [("serde", "rc", "a shared pointer is never serialized")];

/// No manifest turns on a feature the workspace refuses, as serde's `rc`, which writes what a
/// shared pointer holds once for each holder and reads each holder its own (02-engine-core.md,
/// Script state owns its texts and lists).
pub(crate) fn no_manifest_turns_on_a_refused_feature(workspace: &Workspace) {
    assert_eq!(refused_features(workspace.crates()), Vec::<String>::new());
}

/// Each refused feature a crate of `crates` turns on, of a dependency or a dev-dependency, as
/// its crate, the dependency and the feature.
fn refused_features(crates: &[Crate]) -> Vec<String> {
    let mut found = Vec::new();
    for krate in crates {
        let manifest = &krate.manifest;
        for (name, dependency) in manifest.dependencies().chain(manifest.dev_dependencies()) {
            for (refused, feature, _) in REFUSED_FEATURES {
                if name == refused && dependency.features.iter().any(|held| held == feature) {
                    found.push(format!("{}: {name} {feature}", krate.name));
                }
            }
        }
    }
    found
}

#[test]
fn a_manifest_that_turns_on_a_refused_feature_is_found() {
    let sample = |features: &str, section: &str| {
        let manifest = format!(
            "[package]\nname = \"x\"\n\n[{section}]\nserde = {{ workspace = true, features = [{features}] }}\nrc = {{ workspace = true, features = [\"rc\"] }}\n"
        );
        refused_features(&[Crate::sample("x", &manifest)])
    };
    assert_eq!(
        sample("\"derive\", \"rc\"", "dependencies"),
        ["x: serde rc"]
    );
    assert_eq!(sample("\"rc\"", "dev-dependencies"), ["x: serde rc"]);
    assert_eq!(sample("\"derive\"", "dependencies"), Vec::<String>::new());
}

pub(crate) fn each_crates_dir_is_its_package_name_without_the_prefix(workspace: &Workspace) {
    let crates = workspace.crates();
    let misnamed: Vec<String> = crates
        .iter()
        .filter(|krate| krate.name.strip_prefix("campfire-") != Some(krate.dir_name.as_str()))
        .map(|krate| format!("{} in {}", krate.name, krate.dir_name))
        .collect();
    assert_eq!(misnamed, Vec::<String>::new());
    // A group holds crates and groups, and a crate's directory holds no other crate, as
    // `sim/sim` and `capabilities/capabilities` stand beside the crates of their groups.
    assert_eq!(nested_crates(crates), Vec::<String>::new());
    let krate = |path: &str| Crate {
        dir_name: path.rsplit('/').next().unwrap().to_owned(),
        path: path.to_owned(),
        name: String::new(),
        manifest: CargoManifest::default(),
    };
    let sample = [krate("crates/a"), krate("crates/a/b"), krate("crates/ab")];
    assert_eq!(nested_crates(&sample), ["crates/a holds crates/a/b"]);
}

/// Each crate of `crates` whose directory holds another's, with the one it holds.
fn nested_crates(crates: &[Crate]) -> Vec<String> {
    crates
        .iter()
        .flat_map(|outer| {
            let inner = crates
                .iter()
                .filter(|inner| inner.path.starts_with(&format!("{}/", outer.path)));
            inner.map(|inner| format!("{} holds {}", outer.path, inner.path))
        })
        .collect()
}

/// The entries of `manifest`'s `internals` feature.
fn internals_entries(manifest: &CargoManifest) -> &[String] {
    manifest.feature("internals").unwrap_or_default()
}

/// What breaks the rule of the `internals` feature, by crate: a test build turns it on through
/// the dev-dependencies alone, so the code a test or a bench reaches has one gate,
/// `feature = "internals"`. A crate with the feature dev-depends on itself with it, and its
/// feature turns on the feature of each dependency that has it; each dev-dependency on a crate
/// with it turns it on, as a test of one crate uses another's helpers; and no crate has a `bench`
/// feature beside it, nor a dev-dependency on a dependency whose `internals` its own turns on
/// with a strong entry, as a weak one turns on nothing a test build does not hold.
/// What a dev-dependency may be is `dev_dependencies`' rule.
fn internals_problems(manifests: &[Crate]) -> Vec<String> {
    let with_internals = |other: &str| {
        manifests
            .iter()
            .any(|krate| krate.name == other && krate.manifest.feature("internals").is_some())
    };
    let mut problems = Vec::new();
    for Crate { name, manifest, .. } in manifests {
        if manifest.feature("bench").is_some() {
            problems.push(format!("{name} has a bench feature"));
        }
        let own = manifest.feature("internals").is_some();
        let entries = internals_entries(manifest);
        let passes = |other: &str| {
            let passed = [format!("{other}/internals"), format!("{other}?/internals")];
            entries.iter().any(|entry| passed.contains(entry))
        };
        for (other, dependency) in manifest.dependencies() {
            let passed = dependency.turns_internals_on() || passes(other);
            if own && with_internals(other) && !passed {
                problems.push(format!("{name}'s internals leaves {other}'s off"));
            }
        }
        for (other, dependency) in manifest.dev_dependencies() {
            if with_internals(other) && !dependency.turns_internals_on() {
                problems.push(format!("{name} dev-depends on {other} with no internals"));
            }
            let depends = manifest.dependencies().any(|(name, _)| name == other);
            let strong = entries.contains(&format!("{other}/internals"));
            if own && other != name && depends && strong {
                problems.push(format!(
                    "{name} dev-depends on {other}, whose internals its own turns on"
                ));
            }
        }
        let itself = manifest
            .dev_dependencies()
            .any(|(other, dependency)| other == name && dependency.turns_internals_on());
        if own && !itself {
            problems.push(format!("{name} dev-depends on itself with no internals"));
        }
    }
    problems
}

/// The crates whose `internals` the build of `name`'s tests turns on: each dependency of any kind
/// that turns it on, and each crate whose `internals` one of those passes it on to. A weak entry,
/// `x?/internals`, counts for none, as it holds only where another feature turns `x` on.
fn internals_on(manifests: &[Crate], name: &str) -> Vec<String> {
    let manifest = |crate_name: &str| {
        manifests
            .iter()
            .find(|krate| krate.name == crate_name)
            .map(|krate| &krate.manifest)
    };
    let own = manifest(name).unwrap();
    let mut on: Vec<String> = (own.dependencies())
        .chain(own.dev_dependencies())
        .filter(|(_, dependency)| dependency.turns_internals_on())
        .map(|(other, _)| other.to_owned())
        .collect();
    let mut at = 0;
    while let Some(next) = on.get(at) {
        let passed: Vec<String> = manifest(next)
            .map_or_default(internals_entries)
            .iter()
            .filter_map(|entry| entry.strip_suffix("/internals"))
            .filter(|other| !other.ends_with('?') && !on.iter().any(|on| on == other))
            .map(str::to_owned)
            .collect();
        on.extend(passed);
        at += 1;
    }
    on
}

/// The first segment of each path of `text`, a file's, through an `internals` second: the crates
/// whose `internals` it reads, in their paths' spelling; none of a file that names no
/// `internals`, whose lexing is skipped.
pub(crate) fn internals_roots(text: &ParsedCode<'_>) -> BTreeSet<String> {
    let mut named = BTreeSet::new();
    if !text.code.contains("internals") {
        return named;
    }
    for path in text.paths() {
        let mut segments = path.text.split("::");
        if let (Some(root), Some("internals")) = (segments.next(), segments.next()) {
            named.insert(root.to_owned());
        }
    }
    named
}

/// The crates of `manifests` but `name` whose `internals` code of `name` reads, `named` the roots
/// `internals_roots` gives of it, and its tests' build leaves off, as `on`, the crates whose
/// `internals` it turns on, says: such code compiles only where another crate of the build turns
/// it on.
fn internals_read_off(
    manifests: &[Crate],
    name: &str,
    on: &[String],
    named: &BTreeSet<String>,
) -> Vec<String> {
    if named.is_empty() {
        return Vec::new();
    }
    manifests
        .iter()
        .map(|krate| &krate.name)
        .filter(|other| *other != name && !on.contains(other))
        .filter(|other| named.contains(&other.replace('-', "_")))
        .cloned()
        .collect()
}

/// The conditions of `text`, a file's, where it names `internals`: none of a file that does not,
/// which tests no such feature, and its parse is skipped.
pub(crate) fn internals_conditions(text: &ParsedCode<'_>) -> Vec<CfgCondition> {
    if !text.code.contains("internals") {
        return Vec::new();
    }
    CfgCondition::of(text.file())
}

/// The lines of `conditions`, a file's `internals_conditions`, that gate code on a test build or
/// the `internals` feature, where the feature alone gates it.
fn test_or_internals(conditions: &[CfgCondition]) -> Vec<usize> {
    conditions
        .iter()
        .filter(|condition| condition.test_or_internals)
        .map(|condition| condition.line)
        .collect()
}

pub(crate) fn a_test_build_turns_internals_on_and_code_has_one_gate_for_it(workspace: &Workspace) {
    let manifests = workspace.crates();
    assert_eq!(internals_problems(manifests), Vec::<String>::new());
    let mut on_by_crate = BTreeMap::new();
    let mut read_off = Vec::new();
    for file in workspace.sources() {
        let Some(holder) = workspace.holder(&file.path) else {
            continue;
        };
        let on = on_by_crate
            .entry(&holder.name)
            .or_insert_with(|| internals_on(manifests, &holder.name));
        let off = internals_read_off(
            manifests,
            &holder.name,
            on,
            &file.findings().internals_roots,
        );
        if !off.is_empty() {
            read_off.push(format!("{}: {}", file.path, off.join(", ")));
        }
    }
    assert_eq!(read_off, Vec::<String>::new());
    let gated: Vec<String> = workspace
        .sources()
        .iter()
        .flat_map(|file| {
            test_or_internals(&file.findings().internals_conditions)
                .into_iter()
                .map(|line| format!("{}:{line}", file.path))
        })
        .collect();
    assert_eq!(gated, Vec::<String>::new());
}

#[test]
fn the_internals_rule_names_each_crate_that_breaks_it() {
    // `a` has the feature and no dev-dependency on itself, and dev-depends on `b` and `c`; `b` has
    // it on itself, and on `a` without it, and a `bench` feature beside it; `c` has none, and
    // dev-depends on `b`, its dependency, with it. `d` has the feature, leaves its dependency
    // `b`'s off, and dev-depends on it, on `c` and on `campfire-store`. `e` depends on `c` and
    // turns `c`'s on through its own, so its dev-dependency on `c` turns on nothing new.
    let crates = [
        (
            "a",
            "[features]\ninternals = []\n\n[dev-dependencies]\nb.workspace = true\nc.workspace = true\n",
        ),
        (
            "b",
            concat!(
                "[features]\ninternals = []\nbench = []\n\n[dev-dependencies]\n",
                "a.workspace = true\nb = { workspace = true, features = [\"internals\"] }\n"
            ),
        ),
        (
            "c",
            concat!(
                "[dependencies]\nb.workspace = true\n\n[dev-dependencies]\n",
                "b = { workspace = true, features = [\"internals\"] }\n"
            ),
        ),
        (
            "d",
            concat!(
                "[features]\ninternals = [\n    \"a/internals\",\n    \"c?/internals\",\n]\n\n",
                "[dependencies]\nb.workspace = true\n\n[dev-dependencies]\n",
                "b = { workspace = true, features = [\"internals\"] }\nc.workspace = true\n",
                "campfire-store = { workspace = true, features = [\"internals\"] }\n",
                "d = { workspace = true, features = [\"internals\"] }\n"
            ),
        ),
        (
            "e",
            concat!(
                "[features]\ninternals = [\"c/internals\"]\n\n[dependencies]\nc.workspace = true\n\n",
                "[dev-dependencies]\nc = { workspace = true, features = [\"internals\"] }\n",
                "e = { workspace = true, features = [\"internals\"] }\n"
            ),
        ),
    ]
    .map(|(name, manifest)| Crate::sample(name, manifest));
    // `a` turns no crate's on; `b` its own; `c` `b`'s; `d` its own, `a`'s through its own, `b`'s,
    // and `campfire-store`'s, which is not among them, and not `c`'s, which `d` passes on weakly.
    let reads = "x::internals::X; a::internals::A; use b::{\n    internals::B,\n}; data::internals::D; \
                 /// c::internals::C\nfn f() {}";
    let weak = "c::internals::C;";
    let [reads, weak] = [reads, weak].map(|code| internals_roots(&ParsedCode::new("a.rs", code)));
    let off = |name: &str| internals_read_off(&crates, name, &internals_on(&crates, name), &reads);
    assert_eq!(off("a"), ["b"]);
    assert_eq!(off("b"), ["a"]);
    assert_eq!(off("c"), ["a"]);
    assert_eq!(off("d"), Vec::<String>::new());
    let on = internals_on(&crates, "d");
    assert_eq!(internals_read_off(&crates, "d", &on, &weak), ["c"]);
    assert_eq!(
        internals_on(&crates, "d"),
        ["b", "campfire-store", "d", "a"]
    );
    assert_eq!(
        internals_problems(&crates),
        [
            "a dev-depends on b with no internals",
            "a dev-depends on itself with no internals",
            "b has a bench feature",
            "b dev-depends on a with no internals",
            "d's internals leaves b's off",
            "e dev-depends on c, whose internals its own turns on",
        ]
    );
    let text = "#[cfg(feature = \"internals\")]\nmod a;\n#[cfg(any(test, feature = \"internals\"))]\nmod b;\n";
    assert_eq!(
        test_or_internals(&internals_conditions(&ParsedCode::new("a.rs", text))),
        [3]
    );
}

/// The required dependencies of `manifest` that `production`, the crates its crate's production
/// code names, holds none of: a dependency that only code a gate holds uses is optional, and
/// `internals` turns it on.
fn unnamed_dependencies<'a>(
    manifest: &'a CargoManifest,
    production: &BTreeSet<String>,
) -> Vec<&'a str> {
    manifest
        .required()
        .filter(|name| !NamedCrates::names(production, name))
        .collect()
}

/// The optional dependencies of `manifest` that `library`, the crates its crate's library code
/// names, holds none of: one that only its tests name is a dev-dependency.
fn tests_only_optional<'a>(
    manifest: &'a CargoManifest,
    library: &BTreeSet<String>,
) -> Vec<&'a str> {
    manifest
        .dependencies()
        .filter(|(_, dependency)| dependency.optional)
        .map(|(name, _)| name)
        .filter(|name| !NamedCrates::names(library, name))
        .collect()
}

/// The dev-dependencies of `manifest` that `code`, the crates all its crate's code names, holds
/// none of, the crate itself aside, which a crate lists to turn its own `internals` on.
fn unnamed_dev_dependencies<'a>(
    manifest: &'a CargoManifest,
    code: &BTreeSet<String>,
) -> Vec<&'a str> {
    manifest
        .dev_dependencies()
        .map(|(name, _)| name)
        .filter(|name| *name != manifest.name() && !NamedCrates::names(code, name))
        .collect()
}

pub(crate) fn a_dev_dependency_is_named_by_its_crates_code(workspace: &Workspace) {
    let named = workspace.named_by_crate();
    let found: Vec<String> = (workspace.crates().iter().zip(&named))
        .flat_map(|(krate, named)| {
            unnamed_dev_dependencies(&krate.manifest, &named.code)
                .into_iter()
                .map(|name| format!("{} {name}", krate.name))
        })
        .collect();
    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn an_unnamed_dev_dependency_is_found_and_the_crates_own_is_not() {
    // A dev-dependency no code names is found, and one only a comment names; the crate's own
    // entry, which turns its `internals` on, and one a test names are not.
    let manifest = CargoManifest::parse(
        "[package]\nname = \"a\"\n\n[dev-dependencies]\na = { workspace = true, features = [\"internals\"] }\nb.workspace = true\nc-d.workspace = true\n",
    );
    let file = SourceFile::new(
        "src/a.rs",
        "/// Uses `b::f`.\n#[cfg(test)]\nmod tests {\n    use c_d::G;\n}\n",
    );
    let named = &file.findings().named;
    assert_eq!(unnamed_dev_dependencies(&manifest, &named.code), ["b"]);
    let other = SourceFile::new("src/b.rs", "use b::X;\nconst S: &str = \"c_d::Y\";\n");
    let named = &other.findings().named;
    assert_eq!(unnamed_dev_dependencies(&manifest, &named.code), ["c-d"]);
}

pub(crate) fn a_required_dependency_is_named_by_production_code(workspace: &Workspace) {
    let crates = workspace.crates();
    let mut found = Vec::new();
    // A test crate's library is all test code, its `bench.rs` files among it, so its library is
    // what names its dependencies.
    for (krate, named) in crates.iter().zip(&workspace.named_by_crate()) {
        let named = if krate.manifest.kind() == Some(CrateKind::Test) {
            &named.library
        } else {
            &named.production
        };
        for name in unnamed_dependencies(&krate.manifest, named) {
            found.push(format!("{} {name}", krate.name));
        }
    }
    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn an_unnamed_dependency_is_found_where_no_code_names_it() {
    // A plain and an inline dependency are found where no code names them; an optional one, and
    // one a path names, are not, nor one only a comment names.
    let manifest = CargoManifest::parse(
        "[package]\nname = \"a\"\n\n[dependencies]\nb.workspace = true\nc-d = { workspace = true }\ne = { workspace = true, optional = true }\n",
    );
    let production = |text: &str| {
        let file = SourceFile::new("src/a.rs", text);
        unnamed_dependencies(&manifest, &file.findings().named.production)
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<String>>()
    };
    assert_eq!(production(""), ["b", "c-d"]);
    assert_eq!(
        production("use b::X;\nfn f() {\n    c_d::f();\n}\n"),
        Vec::<String>::new()
    );
    // A comment's, a string's and a test's name are none.
    assert_eq!(
        production(
            "/// Calls `b::f`.\nfn f() {\n    // c_d::g();\n    g(\"b::f\");\n}\n#[cfg(test)]\nfn t() {\n    c_d::g();\n}\n"
        ),
        ["b", "c-d"]
    );
}

/// The crates of `crates` whose build turns `internals` on through a normal dependency: one with
/// a required dependency that turns it on, and each that depends so on one of those, as cargo
/// unifies a dependency's features over the build.
fn unifying_internals(crates: &[Crate]) -> BTreeSet<&str> {
    fn required(krate: &Crate) -> impl Iterator<Item = (&str, bool)> {
        (krate.manifest.dependencies())
            .filter(|(_, dependency)| !dependency.optional)
            .map(|(name, dependency)| (name, dependency.turns_internals_on()))
    }
    // An outside crate's feature of the same name, as rhai's, is not the workspace's.
    let members: BTreeSet<&str> = crates.iter().map(|krate| krate.name.as_str()).collect();
    let mut found: BTreeSet<&str> = crates
        .iter()
        .filter(|krate| required(krate).any(|(name, turns)| turns && members.contains(name)))
        .map(|krate| krate.name.as_str())
        .collect();
    loop {
        let next: Vec<&str> = crates
            .iter()
            .filter(|krate| !found.contains(krate.name.as_str()))
            .filter(|krate| required(krate).any(|(name, _)| found.contains(name)))
            .map(|krate| krate.name.as_str())
            .collect();
        if next.is_empty() {
            return found;
        }
        found.extend(next);
    }
}

/// The crates of `crates` whose `internals` gates code of their own: a gate of the feature in
/// one of `sources`, as their paths under `source/` name them, or a target of the crate's that
/// requires the feature. A crate whose feature only passes the feature on gates none.
fn gating_internals<'a>(crates: &'a [Crate], sources: &[SourceFile]) -> BTreeSet<&'a str> {
    let mut found: BTreeSet<&str> = crates
        .iter()
        .filter(|krate| krate.manifest.requires_internals())
        .map(|krate| krate.name.as_str())
        .collect();
    let gates = |file: &&SourceFile| {
        (file.findings().internals_conditions.iter()).any(|condition| condition.tests_internals)
    };
    for file in sources.iter().filter(gates) {
        if let Some(at) = holder(crates, &file.path) {
            found.insert(crates[at].name.as_str());
        }
    }
    found
}

/// The dev-dependencies of `krate` that are also its dependencies, there to turn `internals` on,
/// on a crate of `gating`'s complement among `crates`: one whose feature gates no code of its
/// own, so the tests read no helper of it.
fn needless_internals<'a>(
    krate: &'a Crate,
    crates: &[Crate],
    gating: &BTreeSet<&str>,
) -> Vec<&'a str> {
    let dependencies: Vec<&str> = krate
        .manifest
        .dependencies()
        .map(|(name, _)| name)
        .collect();
    krate
        .manifest
        .dev_dependencies()
        .filter(|(_, dependency)| dependency.turns_internals_on())
        .map(|(name, _)| name)
        .filter(|&other| other != krate.name && dependencies.contains(&other))
        .filter(|other| crates.iter().any(|known| known.name == *other) && !gating.contains(other))
        .collect()
}

pub(crate) fn a_dev_dependency_turns_on_internals_that_gate_code(workspace: &Workspace) {
    let crates = workspace.crates();
    let gating = gating_internals(crates, workspace.sources());
    let found: Vec<String> = crates
        .iter()
        .flat_map(|krate| {
            needless_internals(krate, crates, &gating)
                .into_iter()
                .map(move |other| format!("{} {other}", krate.name))
        })
        .collect();
    assert_eq!(found, Vec::<String>::new());
}

pub(crate) fn the_default_members_are_the_build_that_ships(workspace: &Workspace) {
    // Each member but those that unify `internals`, by its directory under `source/`, sorted, so a
    // cargo command at the root with no `--workspace` builds what ships.
    let crates = workspace.crates();
    let unifying = unifying_internals(crates);
    let mut expected: Vec<&str> = crates
        .iter()
        .filter(|krate| !unifying.contains(krate.name.as_str()))
        .map(|krate| krate.path.as_str())
        .collect();
    expected.sort_unstable();
    assert_eq!(workspace.root().default_members(), expected);
    assert!(unifying.contains("campfire-harness"));
}

pub(crate) fn the_benches_alias_names_each_crate_with_a_bench(workspace: &Workspace) {
    // The `benches` alias selects exactly the crates with a `[[bench]]`, so a case builds with the
    // same features whichever cases run (02-engine-core.md, One selection for every run).
    let benched = crates_with_a_bench(workspace.crates());
    assert_eq!(workspace.cargo_config().packages_of("benches"), benched);
    assert!(benched.contains(&"campfire-sim"));
}

/// The names of the crates of `crates` with a `[[bench]]`, sorted.
fn crates_with_a_bench(crates: &[Crate]) -> Vec<&str> {
    let mut names: Vec<&str> = (crates.iter())
        .filter(|krate| !krate.manifest.bench_names().is_empty())
        .map(|krate| krate.name.as_str())
        .collect();
    names.sort_unstable();
    names
}

pub(crate) fn each_optional_dependency_is_named_by_dep_and_has_no_implicit_feature(
    workspace: &Workspace,
) {
    let found: Vec<String> = workspace
        .crates()
        .iter()
        .flat_map(|krate| {
            let implicit = krate.manifest.implicit_features().into_iter();
            implicit.map(|name| format!("{} {name}", krate.name))
        })
        .collect();
    assert_eq!(found, Vec::<String>::new());
}

pub(crate) fn an_optional_dependency_is_named_by_library_code(workspace: &Workspace) {
    let crates = workspace.crates();
    let mut found = Vec::new();
    for (krate, named) in crates.iter().zip(&workspace.named_by_crate()) {
        for name in tests_only_optional(&krate.manifest, &named.library) {
            found.push(format!("{} {name}", krate.name));
        }
    }
    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn the_name_checks_fail_on_what_breaks_them() {
    let foreign_names = |proxy, text: &str| foreign_names(proxy, &ParsedCode::new("a.rs", text));
    // A proxy's source that names another proxy's call or one of no proxy's, a wrapped `use`
    // too, but not its own, nor a name a comment or a string holds.
    let [store, platform, _, _, codec, _, _] = &PROXIES;
    let text = "use std::{\n    fs::File,\n};\nlet map: HashMap<u8, u8>;\nlet n = 1;";
    assert_eq!(foreign_names(codec, text), ["std::fs", "HashMap"]);
    let mentioned = "/// As `std::fs` reads.\nfn f() { g(\"HashMap\"); }";
    assert_eq!(foreign_names(codec, mentioned), Vec::<&str>::new());
    assert_eq!(
        foreign_names(store, "use std::fs::File;"),
        Vec::<&str>::new()
    );
    // A name two proxies list is each one's; one only the platform lists is not the store's.
    let os = "use std::fs::File;\nlibc::close(fd);";
    assert_eq!(foreign_names(platform, os), Vec::<&str>::new());
    assert_eq!(foreign_names(store, os), ["libc::"]);
}

#[test]
fn an_internals_that_gates_no_code_is_found() {
    // `a` depends on `b`, `c` and `d`, and dev-depends on each with `internals`: `b`'s feature
    // only passes the feature on, so it is found; `c` gates code in a source and `d` requires the
    // feature for a target, so neither is. `e` dev-depends on `b` with no dependency on it, a
    // crate its tests read, which the rule leaves alone.
    let krate = |name: &str, manifest: &str| Crate {
        dir_name: name.to_owned(),
        path: format!("crates/{name}"),
        name: name.to_owned(),
        manifest: CargoManifest::parse(manifest),
    };
    let with = r#" = { workspace = true, features = ["internals"] }"#;
    let sample = [
        krate(
            "a",
            &format!(
                "[dependencies]\nb.workspace = true\nc.workspace = true\nd.workspace = true\n\n\
                 [dev-dependencies]\nb{with}\nc{with}\nd{with}\n"
            ),
        ),
        krate("b", "[features]\ninternals = [\"x/internals\"]\n"),
        krate("c", "[features]\ninternals = []\n"),
        krate(
            "d",
            "[features]\ninternals = []\n\n[[test]]\nname = \"t\"\nrequired-features = [\"internals\"]\n",
        ),
        krate("e", &format!("[dev-dependencies]\nb{with}\n")),
    ];
    let gated = SourceFile::new(
        "crates/c/src/lib.rs",
        "#[cfg(feature = \"internals\")]\nmod helpers;\n",
    );
    let gating = gating_internals(&sample, &[gated]);
    assert_eq!(gating, BTreeSet::from(["c", "d"]));
    let found: Vec<Vec<&str>> = sample
        .iter()
        .map(|krate| needless_internals(krate, &sample, &gating))
        .collect();
    assert_eq!(found, [vec!["b"], vec![], vec![], vec![], vec![]]);
}

#[test]
fn a_crate_unifies_internals_by_a_required_dependency() {
    // A crate that turns `internals` on by a required dependency unifies it, and so does one that
    // depends on it; an optional one, a dev-dependency, or an outside crate's, does not.
    let krate = |name: &str, dependencies: &str| Crate {
        dir_name: name.to_owned(),
        path: name.to_owned(),
        name: name.to_owned(),
        manifest: CargoManifest::parse(&format!(
            "[package]\nname = \"{name}\"\n\n[dependencies]\n{dependencies}"
        )),
    };
    let sample = [
        krate(
            "a",
            "b = { workspace = true, features = [\"internals\"] }\n",
        ),
        krate("b", ""),
        krate("c", "a.workspace = true\n"),
        krate(
            "d",
            "b = { workspace = true, optional = true, features = [\"internals\"] }\n",
        ),
        krate(
            "e",
            "b.workspace = true\n\n[dev-dependencies]\nb = { workspace = true, features = [\"internals\"] }\n",
        ),
        // An outside crate's feature of the same name, as rhai's, is not the workspace's.
        krate(
            "f",
            "rhai = { workspace = true, features = [\"internals\"] }\n",
        ),
    ];
    assert_eq!(unifying_internals(&sample), BTreeSet::from(["a", "c"]));
    let listed = "[workspace]\ndefault-members = [\n    \"crates/a\",\n    \"checks/b\",\n]\n";
    assert_eq!(
        WorkspaceManifest::parse(listed).default_members(),
        ["crates/a", "checks/b"]
    );
}

#[test]
fn the_benches_alias_is_held_to_the_crates_with_a_bench() {
    let sample = [
        Crate::sample("b", "[package]\nname = \"b\"\n\n[[bench]]\nname = \"b\"\n"),
        Crate::sample("a", "[package]\nname = \"a\"\n\n[[bench]]\nname = \"a\"\n"),
        Crate::sample("c", "[package]\nname = \"c\"\n"),
    ];
    assert_eq!(crates_with_a_bench(&sample), ["a", "b"]);
    // An alias that leaves `a` out and names `c`, which holds no bench, selects other crates.
    let config = CargoConfig::parse(
        "[alias]\nbenches = [\"bench\", \"-p\", \"c\", \"-p\", \"b\", \"--bench\", \"*\"]\n",
    );
    assert_eq!(config.packages_of("benches"), ["b", "c"]);
    assert_ne!(config.packages_of("benches"), crates_with_a_bench(&sample));
}

#[test]
fn an_optional_dependency_only_a_test_names_is_found() {
    // An optional dependency that only a test names is found: in a `tests/` file, a `tests.rs`, or
    // an item `#[cfg(test)]` holds; one that `internals` code or a bench names is not, nor a
    // required one.
    let manifest = &CargoManifest::parse(
        "[package]\nname = \"a\"\n\n[dependencies]\nb.workspace = true\nc-d = { workspace = true, optional = true }\ne = { workspace = true, optional = true }\n",
    );
    let library = |path: &str, text: &str| {
        let file = SourceFile::new(path, text);
        file.findings().named.library.clone()
    };
    let gated = "#[cfg(feature = \"internals\")]\nfn f() {\n    c_d::f();\n}\n";
    assert_eq!(
        tests_only_optional(manifest, &library("src/a.rs", gated)),
        ["e"]
    );
    assert_eq!(
        tests_only_optional(manifest, &library("src/bench.rs", "use e::X;")),
        ["c-d"]
    );
    for (path, text) in [
        ("tests/a.rs", "use c_d::X; use e::Y;"),
        ("src/tests.rs", "use c_d::X; use e::Y;"),
        (
            "src/a.rs",
            "#[cfg(test)]\nfn t() {\n    c_d::f();\n    e::g();\n}\n",
        ),
    ] {
        let found = tests_only_optional(manifest, &library(path, text));
        assert_eq!(found, ["c-d", "e"], "{path}");
    }
}
