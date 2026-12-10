//! The layer test: each crate requires only crates of its own layer or one below
//! (02-engine-core.md, Structural rules).

use std::collections::BTreeMap;

use crate::workspace::{Crate, Workspace};

/// The layers of the workspace's crates by their directory under `source/`, lowest first: the
/// base crates, the sim's, the network stack's `net-<name>` crates, the contracts below the
/// capabilities, the capabilities, the session's, `net`, the session over the stack, and the apps,
/// tests and checks above all. The first prefix of a crate's path that a layer names is its
/// (11-net-stack/layering.md, A stack crate depends on Campfire's base crates, never on `sim` or a
/// capability).
const LAYERS: [&[&str]; 8] = [
    &["crates/base/"],
    &["crates/sim/"],
    &["crates/network/net-"],
    &["crates/capabilities/core/"],
    &["crates/capabilities/"],
    &["crates/session/"],
    &["crates/network/net"],
    &["crates/apps/", "crates/test/", "checks/"],
];

/// Where the network stack's crates lie.
const STACK: &str = "crates/network/net-";

/// What a stack crate takes of the sim's layer below it: the numbers, which hold no match's type.
const STACK_TAKES_OF_SIM: [&str; 1] = ["campfire-math"];

/// The layer of the crate at `path`; none for one no layer names.
fn layer(path: &str) -> Option<usize> {
    let within = format!("{path}/");
    LAYERS
        .iter()
        .position(|prefixes| prefixes.iter().any(|prefix| within.starts_with(prefix)))
}

/// Each required dependency of `crates` on a crate of a higher layer, and each crate of no layer.
fn upward(crates: &[Crate]) -> Vec<String> {
    let layers: BTreeMap<&str, Option<usize>> = crates
        .iter()
        .map(|krate| (krate.name.as_str(), layer(&krate.path)))
        .collect();
    let sim = layer("crates/sim");
    let mut found = Vec::new();
    for krate in crates {
        let Some(own) = layers[krate.name.as_str()] else {
            found.push(format!("{} lies in no layer", krate.path));
            continue;
        };
        for other in krate.manifest.required() {
            if let Some(&Some(theirs)) = layers.get(other)
                && theirs > own
            {
                found.push(format!(
                    "{} requires {other}, of a higher layer",
                    krate.name
                ));
            }
            if krate.path.starts_with(STACK)
                && layers.get(other) == Some(&sim)
                && !STACK_TAKES_OF_SIM.contains(&other)
            {
                found.push(format!("{} requires {other}, of the sim", krate.name));
            }
        }
    }
    found
}

pub(crate) fn each_crate_requires_only_its_own_layer_or_lower(workspace: &Workspace) {
    assert_eq!(upward(workspace.crates()), Vec::<String>::new());
}

#[test]
fn the_layer_rule_fails_on_what_breaks_it() {
    // A base crate that requires a sim crate breaks it; a sim crate that requires a base one,
    // and one that requires a test crate optionally, as its benches do, keep it; `net` takes a
    // session crate, which a stack crate may not, nor `sim` or a capability, where it takes
    // `math`.
    let sample = |path: &str, name: &str, dependencies: &str| {
        let mut krate = Crate::sample(
            name,
            &format!("[package]\nname = \"{name}\"\n\n[dependencies]\n{dependencies}"),
        );
        krate.path = path.to_owned();
        krate
    };
    let crates = [
        sample(
            "crates/base/common",
            "common",
            "campfire-math.workspace = true\n",
        ),
        sample(
            "crates/sim/math",
            "campfire-math",
            "common.workspace = true\nmeasure = { workspace = true, optional = true }\n",
        ),
        sample("crates/test/measure", "measure", ""),
        sample("crates/session/host", "host", "net-core.workspace = true\n"),
        sample(
            "crates/network/net-core",
            "net-core",
            "host.workspace = true\nsim.workspace = true\ncampfire-math.workspace = true\n",
        ),
        sample("crates/sim/sim", "sim", ""),
        sample("crates/capabilities/units", "units", ""),
        sample(
            "crates/network/net-link",
            "net-link",
            "units.workspace = true\n",
        ),
        sample("crates/network/net", "net", "host.workspace = true\n"),
        sample("crates/other/x", "x", ""),
    ];
    assert_eq!(
        upward(&crates),
        [
            "common requires campfire-math, of a higher layer",
            "net-core requires host, of a higher layer",
            "net-core requires sim, of the sim",
            "net-link requires units, of a higher layer",
            "crates/other/x lies in no layer",
        ]
    );
}
