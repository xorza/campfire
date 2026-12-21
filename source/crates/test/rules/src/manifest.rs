use std::collections::BTreeMap;

use campfire_codec::Toml;
use serde::Deserialize;

/// A crate's kind, which its manifest names under `[package.metadata.campfire]`
/// (02-engine-core.md, Every crate declares its kind).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum CrateKind {
    /// One problem, with no engine under it.
    Problem,
    /// A problem crate that holds an IO: sockets, or the emulator's wires.
    Io,
    /// The one crate that makes a group of the banned calls.
    Proxy,
    /// What binds problem crates to Bevy's ECS, or a problem whose nouns are entities.
    Glue,
    /// What only tests build: fixtures, harnesses and the rules.
    Test,
    /// A binary that checks the engine and never ships.
    Check,
    /// A binary that ships.
    App,
}

impl CrateKind {
    /// Its name, as a manifest writes it.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Problem => "problem",
            Self::Io => "io",
            Self::Proxy => "proxy",
            Self::Glue => "glue",
            Self::Test => "test",
            Self::Check => "check",
            Self::App => "app",
        }
    }
}

/// A crate's `Cargo.toml`, as the rules read it: every section a crate may hold, and no other, so
/// a manifest that holds one the rules do not know fails to read.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct CargoManifest {
    #[serde(default)]
    package: Package,
    #[serde(default)]
    lib: Lib,
    #[serde(default)]
    features: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    dependencies: BTreeMap<String, CargoDependency>,
    #[serde(default)]
    dev_dependencies: BTreeMap<String, CargoDependency>,
    /// The dependencies of a platform, by its `cfg`.
    #[serde(default)]
    target: BTreeMap<String, TargetDependencies>,
    #[serde(default)]
    test: Vec<BuildTarget>,
    #[serde(default)]
    bench: Vec<BuildTarget>,
    #[serde(default)]
    lints: Lints,
}

/// The `[package]` section: its name and its metadata; the rest the workspace gives.
#[derive(Debug, Deserialize)]
struct Package {
    #[serde(default)]
    name: String,
    /// Whether cargo takes each `tests/<name>.rs` and `tests/<name>/main.rs` as a test target.
    #[serde(default = "Package::autotests")]
    autotests: bool,
    #[serde(default)]
    metadata: Metadata,
}

impl Package {
    /// Cargo's default of `autotests`.
    const fn autotests() -> bool {
        true
    }
}

impl Default for Package {
    fn default() -> Self {
        Self {
            name: String::new(),
            autotests: Self::autotests(),
            metadata: Metadata::default(),
        }
    }
}

#[derive(Debug, Default, Deserialize)]
struct Metadata {
    #[serde(default)]
    campfire: Campfire,
}

#[derive(Debug, Default, Deserialize)]
struct Campfire {
    kind: Option<CrateKind>,
}

/// The `[lib]` section, of no other key, so the library's target keeps its package's name, as
/// the nextest filters' rule names its binary.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct Lib {
    #[serde(default)]
    proc_macro: bool,
}

/// A platform's section: the tables a crate may hold under it, and no other, so one the rules do
/// not read, as its build-dependencies, fails to read.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct TargetDependencies {
    #[serde(default)]
    dependencies: BTreeMap<String, CargoDependency>,
    #[serde(default)]
    dev_dependencies: BTreeMap<String, CargoDependency>,
}

#[derive(Debug, Default, Deserialize)]
struct Lints {
    #[serde(default)]
    workspace: bool,
}

/// A `[[test]]` or a `[[bench]]` target.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
struct BuildTarget {
    name: Option<String>,
    /// Its root file's path in its crate.
    path: Option<String>,
    #[serde(default)]
    required_features: Vec<String>,
}

/// A dependency, as a version alone or as a table.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(from = "DependencyForm")]
pub(crate) struct CargoDependency {
    /// Whether a feature turns it on.
    pub(crate) optional: bool,
    /// The features of its own it turns on.
    pub(crate) features: Vec<String>,
    /// Whether it takes all but its features and `optional` from the workspace's table: no version,
    /// path or `default-features` of its own.
    pub(crate) inherited: bool,
}

impl CargoDependency {
    /// Whether it turns its `internals` on.
    pub(crate) fn turns_internals_on(&self) -> bool {
        self.features.iter().any(|feature| feature == "internals")
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum DependencyForm {
    Version(#[expect(dead_code, reason = "a version alone names no feature")] String),
    Table {
        #[serde(default)]
        optional: bool,
        #[serde(default)]
        features: Vec<String>,
        #[serde(default)]
        workspace: bool,
        version: Option<String>,
        path: Option<String>,
        #[serde(rename = "default-features")]
        default_features: Option<bool>,
    },
}

impl From<DependencyForm> for CargoDependency {
    fn from(form: DependencyForm) -> Self {
        match form {
            DependencyForm::Version(_) => Self::default(),
            DependencyForm::Table {
                optional,
                features,
                workspace,
                version,
                path,
                default_features,
            } => Self {
                optional,
                features,
                inherited: workspace
                    && version.is_none()
                    && path.is_none()
                    && default_features.is_none(),
            },
        }
    }
}

impl CargoManifest {
    /// The manifest `text` holds.
    pub(crate) fn parse(text: &str) -> Self {
        Toml::parse(text).unwrap_or_else(|error| panic!("a manifest reads: {error}"))
    }

    /// The package's name.
    pub(crate) fn name(&self) -> &str {
        &self.package.name
    }

    /// The kind the manifest names, if it names one.
    pub(crate) const fn kind(&self) -> Option<CrateKind> {
        self.package.metadata.campfire.kind
    }

    /// Each dependency, a target's among them, by its name, sorted.
    pub(crate) fn dependencies(&self) -> impl Iterator<Item = (&str, &CargoDependency)> {
        let targets = self.target.values().flat_map(|target| &target.dependencies);
        self.dependencies
            .iter()
            .chain(targets)
            .map(|(name, dependency)| (name.as_str(), dependency))
    }

    /// The dependencies the build requires, not those a feature turns on.
    pub(crate) fn required(&self) -> impl Iterator<Item = &str> {
        self.dependencies()
            .filter(|(_, dependency)| !dependency.optional)
            .map(|(name, _)| name)
    }

    /// Each dev-dependency, a target's among them, by its name, sorted.
    pub(crate) fn dev_dependencies(&self) -> impl Iterator<Item = (&str, &CargoDependency)> {
        let targets = (self.target.values()).flat_map(|target| &target.dev_dependencies);
        self.dev_dependencies
            .iter()
            .chain(targets)
            .map(|(name, dependency)| (name.as_str(), dependency))
    }

    /// The names of its features.
    pub(crate) fn feature_names(&self) -> impl Iterator<Item = &str> {
        self.features.keys().map(String::as_str)
    }

    /// The entries of the feature `name`, if the manifest has it.
    pub(crate) fn feature(&self, name: &str) -> Option<&[String]> {
        self.features.get(name).map(Vec::as_slice)
    }

    /// The optional dependencies that no feature names by `dep:`, each of which Cargo then gives
    /// an implicit feature of its name: a feature of the crate's that names no feature of its, and
    /// which `--all-features` sets and no build of the crate's own features does.
    pub(crate) fn implicit_features(&self) -> Vec<&str> {
        let entries: Vec<&str> = self
            .features
            .values()
            .flatten()
            .map(String::as_str)
            .collect();
        self.dependencies()
            .filter(|(_, dependency)| dependency.optional)
            .map(|(name, _)| name)
            .filter(|name| {
                !entries
                    .iter()
                    .any(|entry| entry.strip_prefix("dep:") == Some(name))
            })
            .collect()
    }

    /// Whether its library is a procedural macro's.
    pub(crate) const fn is_proc_macro(&self) -> bool {
        self.lib.proc_macro
    }

    /// Whether it takes the workspace's lints.
    pub(crate) const fn takes_workspace_lints(&self) -> bool {
        self.lints.workspace
    }

    /// The names of its `[[bench]]` targets, in their order; one of no name as its crate's.
    pub(crate) fn bench_names(&self) -> Vec<String> {
        self.bench
            .iter()
            .map(|bench| bench.name.clone().unwrap_or_else(|| self.name().to_owned()))
            .collect()
    }

    /// Each `[[test]]` target's name and its root file's path in its crate, `tests/<name>.rs` by
    /// cargo's default, in their order.
    pub(crate) fn test_targets(&self) -> Vec<(String, String)> {
        self.test
            .iter()
            .map(|test| {
                let name = test.name.clone().expect("a test target has a name");
                let path = test
                    .path
                    .clone()
                    .unwrap_or_else(|| format!("tests/{name}.rs"));
                (name, path)
            })
            .collect()
    }

    /// Whether cargo finds its test targets under `tests/` beside those it names.
    pub(crate) const fn autotests(&self) -> bool {
        self.package.autotests
    }

    /// Whether a test or bench target of its own requires `internals`.
    pub(crate) fn requires_internals(&self) -> bool {
        self.test
            .iter()
            .chain(&self.bench)
            .any(|built| built.required_features.iter().any(|f| f == "internals"))
    }
}

/// The workspace's `.cargo/config.toml`: its aliases, each as the list of words cargo runs.
#[derive(Debug, Deserialize)]
pub(crate) struct CargoConfig {
    #[serde(default)]
    alias: BTreeMap<String, Vec<String>>,
}

impl CargoConfig {
    /// The configuration `text` holds.
    pub(crate) fn parse(text: &str) -> Self {
        Toml::parse(text).unwrap_or_else(|error| panic!("the cargo configuration reads: {error}"))
    }

    /// The packages the alias `name` selects by `-p`, sorted.
    pub(crate) fn packages_of(&self, name: &str) -> Vec<&str> {
        let words = (self.alias.get(name)).unwrap_or_else(|| panic!("no alias `{name}`"));
        let mut packages: Vec<&str> = (words.windows(2))
            .filter(|pair| pair[0] == "-p")
            .map(|pair| pair[1].as_str())
            .collect();
        packages.sort_unstable();
        packages
    }
}

/// The workspace's own `Cargo.toml`: the members its commands build when they name none, and the
/// sources it patches.
#[derive(Debug, Deserialize)]
pub(crate) struct WorkspaceManifest {
    workspace: Workspace,
    /// Each patched crate of each registry, by the registry's name, then the crate's.
    #[serde(default)]
    patch: BTreeMap<String, BTreeMap<String, PatchSource>>,
}

/// Where a patch takes a crate from: a commit of a repository.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PatchSource {
    pub(crate) git: String,
    pub(crate) rev: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
struct Workspace {
    #[serde(default)]
    default_members: Vec<String>,
    #[serde(default)]
    dependencies: BTreeMap<String, WorkspaceDependency>,
}

/// A dependency of the workspace's table, as its members inherit it, by a version alone or as a
/// table.
#[derive(Debug, Default, Deserialize)]
#[serde(from = "WorkspaceDependencyForm")]
struct WorkspaceDependency {
    path: Option<String>,
    default_features: Option<bool>,
    features: Vec<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum WorkspaceDependencyForm {
    Version(#[expect(dead_code, reason = "a version alone takes the defaults")] String),
    Table {
        path: Option<String>,
        #[serde(rename = "default-features")]
        default_features: Option<bool>,
        #[serde(default)]
        features: Vec<String>,
    },
}

impl From<WorkspaceDependencyForm> for WorkspaceDependency {
    fn from(form: WorkspaceDependencyForm) -> Self {
        match form {
            WorkspaceDependencyForm::Version(_) => Self::default(),
            WorkspaceDependencyForm::Table {
                path,
                default_features,
                features,
            } => Self {
                path,
                default_features,
                features,
            },
        }
    }
}

impl WorkspaceManifest {
    /// The manifest `text` holds.
    pub(crate) fn parse(text: &str) -> Self {
        Toml::parse(text).unwrap_or_else(|error| panic!("the workspace's manifest reads: {error}"))
    }

    /// The paths of its default members, in its order.
    pub(crate) fn default_members(&self) -> &[String] {
        &self.workspace.default_members
    }

    /// Each patch, by its registry's name and its crate's, sorted.
    pub(crate) fn patches(&self) -> impl Iterator<Item = (&str, &str, &PatchSource)> {
        self.patch.iter().flat_map(|(registry, crates)| {
            (crates.iter()).map(move |(name, source)| (registry.as_str(), name.as_str(), source))
        })
    }

    /// The names of the external dependencies of its table, by no path, that take a default
    /// feature or turn a feature on, which its members should each name.
    pub(crate) fn shared_features(&self) -> Vec<&str> {
        self.workspace
            .dependencies
            .iter()
            .filter(|(_, dependency)| {
                dependency.path.is_none()
                    && (dependency.default_features != Some(false)
                        || !dependency.features.is_empty())
            })
            .map(|(name, _)| name.as_str())
            .collect()
    }
}

#[test]
fn a_manifest_reads_each_form_of_a_dependency_and_fails_on_a_section_it_does_not_know() {
    // A dependency by a version, a dotted key, a table, a dotted section and a target's, and a
    // dev-dependency; the target's condition is spelled in parts, so this file names no OS.
    let manifest = CargoManifest::parse(concat!(
        "[package]\nname = \"x\"\nversion.workspace = true\n\n",
        "[package.metadata.campfire]\nkind = \"glue\"\n\n",
        "[features]\ni = [\"dep:t\"]\n\n[dependencies]\n",
        "a = \"1\"\nb.workspace = true\nt = { workspace = true, optional = true }\n",
        "u = { workspace = true, features = [\"internals\"] }\n\n",
        "[dependencies.v]\nversion = \"2\"\n\n",
        "[target.'cfg(",
        "un",
        "ix)'.dependencies]\nl.workspace = true\n\n[dev-dependencies]\nd.workspace = true\n",
        "\n[target.'cfg(",
        "un",
        "ix)'.dev-dependencies]\nproptest.workspace = true\n",
        "\n[[test]]\nname = \"s\"\nrequired-features = [\"internals\"]\n",
    ));
    let names: Vec<&str> = manifest.dependencies().map(|(name, _)| name).collect();
    assert_eq!(names, ["a", "b", "t", "u", "v", "l"]);
    let required: Vec<&str> = manifest.required().collect();
    assert_eq!(required, ["a", "b", "u", "v", "l"]);
    let dev: Vec<&str> = manifest.dev_dependencies().map(|(name, _)| name).collect();
    assert_eq!(dev, ["d", "proptest"]);
    assert_eq!(manifest.name(), "x");
    assert_eq!(manifest.kind(), Some(CrateKind::Glue));
    assert_eq!(manifest.feature("i"), Some(&["dep:t".to_owned()][..]));
    assert!(manifest.requires_internals() && !manifest.is_proc_macro());
    assert!(!manifest.takes_workspace_lints());
    assert!(CargoManifest::parse("[lints]\nworkspace = true\n").takes_workspace_lints());
    let turns: Vec<&str> = manifest
        .dependencies()
        .filter(|(_, dependency)| dependency.turns_internals_on())
        .map(|(name, _)| name)
        .collect();
    assert_eq!(turns, ["u"]);
    // `t` is named by `dep:`; `w`, turned on by a feature of its own, and `y`, by none, as `y?/x`
    // turns nothing on, each have an implicit feature.
    let optionals = CargoManifest::parse(concat!(
        "[features]\na = [\"dep:t\", \"w/x\", \"y?/x\"]\n\n[dependencies]\n",
        "t = { workspace = true, optional = true }\nw = { workspace = true, optional = true }\n",
        "y = { workspace = true, optional = true }\n",
    ));
    assert_eq!(optionals.implicit_features(), ["w", "y"]);
    // A section the rules do not read fails, a platform's as the crate's own.
    for unknown in [
        "[build-dependencies]\na = \"1\"\n".to_owned(),
        [
            "[target.'cfg(",
            "un",
            "ix)'.build-dependencies]\na = \"1\"\n",
        ]
        .concat(),
    ] {
        assert!(Toml::parse::<CargoManifest>(&unknown).is_err(), "{unknown}");
    }
}
