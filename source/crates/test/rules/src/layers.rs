//! The layer test: each crate requires only crates of its own layer or of one its layer takes
//! (02-engine-core.md, Layers).

use std::collections::BTreeMap;

use crate::examined::Examined;
use crate::manifest::CrateKind;
use crate::workspace::{Crate, Workspace};

/// A layer of the workspace's crates: the directories under `source/` that hold them, and the
/// layers they may require beside their own.
#[derive(Debug)]
struct Layer {
    name: &'static str,
    dirs: &'static [&'static str],
    takes: &'static [&'static str],
}

/// The layers, each after every layer it takes. A crate's layer is the one whose directory is the
/// longest prefix of its path, so the core's contracts are not the capabilities'.
const LAYERS: [Layer; 7] = [
    Layer {
        name: "base",
        dirs: &["crates/base/"],
        takes: &[],
    },
    Layer {
        name: "sim",
        dirs: &["crates/sim/"],
        takes: &["base"],
    },
    Layer {
        name: "network",
        dirs: &["crates/network/"],
        takes: &["base"],
    },
    Layer {
        name: "core",
        dirs: &["crates/capabilities/core/"],
        takes: &["base", "sim"],
    },
    Layer {
        name: "capabilities",
        dirs: &["crates/capabilities/"],
        takes: &["base", "sim", "core"],
    },
    Layer {
        name: "session",
        dirs: &["crates/session/"],
        takes: &["base", "sim", "network", "core", "capabilities"],
    },
    Layer {
        name: "roots",
        dirs: &["crates/apps/", "crates/test/", "checks/"],
        takes: &["base", "sim", "network", "core", "capabilities", "session"],
    },
];

/// The layer of `layers` whose directory is the longest prefix of the crate at `path`; none for a
/// crate no layer holds.
fn layer<'a>(layers: &'a [Layer], path: &str) -> Option<&'a Layer> {
    let within = format!("{path}/");
    layers
        .iter()
        .flat_map(|layer| layer.dirs.iter().map(move |dir| (dir, layer)))
        .filter(|(dir, _)| within.starts_with(**dir))
        .max_by_key(|(dir, _)| dir.len())
        .map(|(_, layer)| layer)
}

/// What breaks the table: a layer that takes one that is not before it, which also refuses a
/// cycle and a name of no layer, and a directory two layers hold.
fn table_problems(layers: &[Layer]) -> Vec<String> {
    let mut problems = Vec::new();
    for (index, layer) in layers.iter().enumerate() {
        let before = &layers[..index];
        for taken in layer.takes {
            if !before.iter().any(|earlier| earlier.name == *taken) {
                problems.push(format!("{} takes {taken}, no layer before it", layer.name));
            }
        }
        for dir in layer.dirs {
            if before.iter().any(|earlier| earlier.dirs.contains(dir)) {
                problems.push(format!("{dir} is held twice"));
            }
        }
    }
    problems
}

/// Each crate of no layer, and each dependency, required or optional, on a crate of a layer its
/// crate's layer does not take, but an optional one on a test crate, which the kind rule holds.
fn layer_problems(layers: &[Layer], crates: &[Crate]) -> Vec<String> {
    let of: BTreeMap<&str, &Crate> = crates
        .iter()
        .map(|krate| (krate.name.as_str(), krate))
        .collect();
    let mut problems = Vec::new();
    for krate in crates {
        let Some(own) = layer(layers, &krate.path) else {
            problems.push(format!("{} lies in no layer", krate.path));
            continue;
        };
        for (name, dependency) in krate.manifest.dependencies() {
            let Some(other) = of.get(name) else {
                continue;
            };
            let Some(theirs) = layer(layers, &other.path) else {
                continue;
            };
            let tested = dependency.optional && other.manifest.kind() == Some(CrateKind::Test);
            if theirs.name != own.name && !own.takes.contains(&theirs.name) && !tested {
                problems.push(format!(
                    "{} requires {name}, of the {} layer, which the {} layer does not take",
                    krate.name, theirs.name, own.name
                ));
            }
        }
    }
    problems
}

pub(crate) fn each_crate_requires_only_its_own_layer_or_lower(workspace: &Workspace) -> Examined {
    assert_eq!(table_problems(&LAYERS), Vec::<String>::new());
    assert_eq!(
        layer_problems(&LAYERS, workspace.crates()),
        Vec::<String>::new()
    );
    Examined(workspace.crates().len())
}

#[test]
fn the_layer_rule_fails_on_what_breaks_it() {
    // A base crate that requires a sim crate, a capability that requires a network crate and a
    // network crate that requires a sim crate break it, optional or not; a sim crate that requires
    // a base one, and one that requires a test crate optionally, as its benches do, keep it, as
    // the session's crate keeps it with both; a contract of the core takes no capability.
    let sample = |path: &str, name: &str, kind: &str, dependencies: &str| {
        let mut krate = Crate::sample(
            name,
            &format!(
                "[package]\nname = \"{name}\"\n\n[package.metadata.campfire]\nkind = \"{kind}\"\n\n\
                 [dependencies]\n{dependencies}"
            ),
        );
        krate.path = path.to_owned();
        krate
    };
    let crates = [
        sample(
            "crates/base/common",
            "common",
            "problem",
            "math.workspace = true\n",
        ),
        sample(
            "crates/sim/math",
            "math",
            "problem",
            "common.workspace = true\nmeasure = { workspace = true, optional = true }\n",
        ),
        sample("crates/test/measure", "measure", "test", ""),
        sample(
            "crates/capabilities/units",
            "units",
            "glue",
            "udp.workspace = true\n",
        ),
        sample(
            "crates/capabilities/core/names",
            "names",
            "glue",
            "units.workspace = true\n",
        ),
        sample(
            "crates/network/net-udp",
            "udp",
            "problem",
            "math = { workspace = true, optional = true }\n",
        ),
        sample(
            "crates/session/session",
            "session",
            "glue",
            "udp.workspace = true\nunits.workspace = true\n",
        ),
        sample("crates/other/x", "x", "problem", ""),
    ];
    assert_eq!(
        layer_problems(&LAYERS, &crates),
        [
            "common requires math, of the sim layer, which the base layer does not take",
            "units requires udp, of the network layer, which the capabilities layer does not take",
            "names requires units, of the capabilities layer, which the core layer does not take",
            "udp requires math, of the sim layer, which the network layer does not take",
            "crates/other/x lies in no layer",
        ]
    );
    // The table: a layer that takes one after it, or one of no name, and a directory held twice.
    let table = [
        Layer {
            name: "low",
            dirs: &["crates/low/"],
            takes: &["high"],
        },
        Layer {
            name: "high",
            dirs: &["crates/high/", "crates/low/"],
            takes: &["low", "none"],
        },
    ];
    assert_eq!(
        table_problems(&table),
        [
            "low takes high, no layer before it",
            "high takes none, no layer before it",
            "crates/low/ is held twice",
        ]
    );
}
