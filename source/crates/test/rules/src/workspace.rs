use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use campfire_store::internals::TestDir;
use campfire_store::{DirEntries, DirEntry, EntryKind, InputFile};
use campfire_threads::Parallel;

use crate::manifest::{CargoConfig, CargoDependency, CargoManifest, WorkspaceManifest};
use crate::named_crates::NamedCrates;
use crate::source_file::SourceFile;
use crate::source_files::SourceFiles;

/// The most bytes a rule reads of a file of the repository's own: far past any it holds.
pub(crate) const FILE_LEN: usize = 1 << 20;

/// The text of the workspace's file at `path`.
pub(crate) fn read(path: &str) -> String {
    InputFile::read_text(Path::new(path), FILE_LEN).unwrap()
}

/// The workspace's `source/` directory, three levels over this crate's manifest:
/// `crates/test/rules`.
pub(crate) fn source() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."))
}

/// The crates of the workspace a match runs on, by name: the release and each crate of the
/// workspace its required dependencies reach, of `manifests`, the workspace's.
pub(crate) fn sim_closure(manifests: &[Crate]) -> BTreeSet<String> {
    let workspace = |name: &str| manifests.iter().any(|krate| krate.name == name);
    let mut reached = required_closure(manifests, "campfire-capabilities");
    reached.retain(|name| workspace(name));
    reached.insert("campfire-capabilities".to_owned());
    reached
}

/// Every crate the build of `name`, a crate of `manifests`, requires, by name: its required
/// dependencies, and theirs through each crate of the workspace, as a dependency from outside it
/// names its own in no manifest here.
pub(crate) fn required_closure(manifests: &[Crate], name: &str) -> BTreeSet<String> {
    let manifest = |name: &str| {
        manifests
            .iter()
            .find(|krate| krate.name == name)
            .map(|krate| &krate.manifest)
    };
    let mut reached = BTreeSet::new();
    let mut next = vec![name.to_owned()];
    while let Some(at) = next.pop() {
        let Some(manifest) = manifest(&at) else {
            continue;
        };
        for other in manifest.required() {
            if reached.insert(other.to_owned()) {
                next.push(other.to_owned());
            }
        }
    }
    reached
}

/// Whether a build follows the dev-dependencies of the crate it starts from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DevEdges {
    /// Its dependencies alone, as its test build holds them besides its dev-dependencies.
    Left,
    /// Its dependencies and its dev-dependencies: the whole of its tests' build.
    Followed,
}

/// Every crate the test build of `name`, a crate of `manifests`, holds but itself: its
/// dependencies with its own `internals` on, each feature its dependencies and dev-dependencies
/// turn on them, and, past them, each dependency of a crate of the workspace with the features its
/// edge turns on; a crate outside the workspace is reached as a manifest here names it. With
/// `DevEdges::Followed`, its dev-dependencies too.
pub(crate) fn test_build<'a>(
    manifests: &'a [Crate],
    name: &str,
    dev_edges: DevEdges,
) -> BTreeSet<&'a str> {
    let Crate {
        name: root,
        manifest,
        ..
    } = manifests
        .iter()
        .find(|krate| krate.name == name)
        .expect("a test build starts at a crate of the workspace");
    let mut build = FeatureBuild {
        manifests,
        crates: BTreeSet::new(),
        features: BTreeSet::new(),
        enabled: BTreeSet::new(),
        waiting: Vec::new(),
        next: vec![Step::Crate(root)],
    };
    if manifest.feature("internals").is_some() {
        build.next.push(Step::Feature(root, "internals"));
    }
    for (other, dependency) in manifest.dev_dependencies() {
        let normal = manifest.dependencies().any(|(name, _)| name == other);
        if normal || dev_edges == DevEdges::Followed {
            build.edge(other, dependency);
        }
    }
    build.run();
    build.crates.remove(root.as_str());
    build.crates
}

/// A build's walk of the crates and features it turns on, from the steps it has yet to take.
#[derive(Debug)]
struct FeatureBuild<'a> {
    manifests: &'a [Crate],
    crates: BTreeSet<&'a str>,
    features: BTreeSet<(&'a str, &'a str)>,
    /// Each optional dependency a crate's features turned on: the crate, and the dependency.
    enabled: BTreeSet<(&'a str, &'a str)>,
    /// Each weak entry, `x?/f`, of an optional `x` that no feature turned on yet: the crate, `x`,
    /// and `f`.
    waiting: Vec<(&'a str, &'a str, &'a str)>,
    next: Vec<Step<'a>>,
}

/// One step of a build: a crate it holds, or a feature it turns on in a crate.
#[derive(Debug, Clone, Copy)]
enum Step<'a> {
    Crate(&'a str),
    Feature(&'a str, &'a str),
}

impl<'a> FeatureBuild<'a> {
    fn manifest(&self, name: &str) -> Option<&'a CargoManifest> {
        let manifests = self.manifests;
        manifests
            .iter()
            .find(|krate| krate.name == name)
            .map(|krate| &krate.manifest)
    }

    fn edge(&mut self, other: &'a str, dependency: &'a CargoDependency) {
        self.next.push(Step::Crate(other));
        for feature in &dependency.features {
            self.next.push(Step::Feature(other, feature));
        }
    }

    /// Holds `other`, a dependency of `name` through `dependency`, which a feature of `name` turns
    /// on: an optional one holds from now on, with each weak entry of `name` that waited for it.
    fn turn_on_dependency(
        &mut self,
        name: &'a str,
        other: &'a str,
        dependency: &'a CargoDependency,
    ) {
        self.edge(other, dependency);
        if dependency.optional && self.enabled.insert((name, other)) {
            let waited = (self.waiting.iter()).filter(|&&(of, on, _)| of == name && on == other);
            self.next
                .extend(waited.map(|&(_, _, inner)| Step::Feature(other, inner)));
        }
    }

    fn run(&mut self) {
        while let Some(step) = self.next.pop() {
            match step {
                Step::Crate(name) => self.hold(name),
                Step::Feature(name, feature) => self.turn_on(name, feature),
            }
        }
    }

    /// Holds the crate `name` and each dependency its build requires.
    fn hold(&mut self, name: &'a str) {
        if !self.crates.insert(name) {
            return;
        }
        let Some(manifest) = self.manifest(name) else {
            return;
        };
        for (other, dependency) in manifest.dependencies() {
            if !dependency.optional {
                self.edge(other, dependency);
            }
        }
    }

    /// Turns on `feature` of the crate `name`: each entry of the feature, or the optional
    /// dependency of that name. A weak entry, `x?/f`, turns `f` on of a required `x`, and of an
    /// optional one once a feature of `name` turns it on, as Cargo's does.
    fn turn_on(&mut self, name: &'a str, feature: &'a str) {
        if !self.features.insert((name, feature)) {
            return;
        }
        self.next.push(Step::Crate(name));
        let Some(manifest) = self.manifest(name) else {
            return;
        };
        let dependency = |other: &str| {
            manifest
                .dependencies()
                .find(|(dependency_name, _)| *dependency_name == other)
        };
        let Some(entries) = manifest.feature(feature) else {
            if let Some((other, dependency)) = dependency(feature) {
                self.turn_on_dependency(name, other, dependency);
            }
            return;
        };
        for entry in entries {
            if let Some(other) = entry.strip_prefix("dep:") {
                if let Some((other, dependency)) = dependency(other) {
                    self.turn_on_dependency(name, other, dependency);
                }
            } else if let Some((other, inner)) = entry.split_once('/') {
                let weak = other.ends_with('?');
                let Some((other, dependency)) = dependency(other.trim_end_matches('?')) else {
                    continue;
                };
                if !weak {
                    self.turn_on_dependency(name, other, dependency);
                } else if dependency.optional && !self.enabled.contains(&(name, other)) {
                    self.waiting.push((name, other, inner));
                    continue;
                }
                self.next.push(Step::Feature(other, inner));
            } else {
                self.next.push(Step::Feature(name, entry));
            }
        }
    }
}

/// A crate of the workspace: its directory's name, its package's name, and its manifest.
#[derive(Debug)]
pub(crate) struct Crate {
    pub(crate) dir_name: String,
    /// Its directory's path under `source/`, as `sources` names a file's.
    pub(crate) path: String,
    pub(crate) name: String,
    pub(crate) manifest: CargoManifest,
}

impl Crate {
    /// A crate of the name `name` at `crates/<name>`, of the manifest `text`, as a rule's sample
    /// gives one.
    pub(crate) fn sample(name: &str, text: &str) -> Self {
        Self {
            dir_name: name.to_owned(),
            path: format!("crates/{name}"),
            name: name.to_owned(),
            manifest: CargoManifest::parse(text),
        }
    }

    /// Its dependencies, sorted.
    pub(crate) fn dependencies(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .manifest
            .dependencies()
            .map(|(name, _)| name.to_owned())
            .collect();
        names.sort_unstable();
        names
    }
}

/// The workspace as the rules read it: its crates, each with its manifest, its own manifest and
/// its configuration files, each read once, by one walk, so a rule opens none of them; and its
/// Rust sources, read once on the first rule that asks.
#[derive(Debug)]
pub(crate) struct Workspace {
    /// Its `source/` directory.
    source: PathBuf,
    crates: Vec<Crate>,
    root: WorkspaceManifest,
    cargo_config: CargoConfig,
    clippy: ClippyFiles,
    sources: OnceLock<Vec<SourceFile>>,
}

/// Clippy's configuration files of the workspace. Clippy reads the nearest of a crate's directory
/// and those over it alone, so one of a crate's or a group's own replaces the workspace's for the
/// crates below it.
#[derive(Debug)]
pub(crate) struct ClippyFiles {
    /// The text of `source/clippy.toml`.
    pub(crate) workspace: String,
    /// Every other `clippy.toml` and `.clippy.toml`: `source/.clippy.toml`, and each in a
    /// directory the walk of the crates passed, by its path under `source/`, with its text.
    pub(crate) own: BTreeMap<String, String>,
}

impl ClippyFiles {
    /// The names Clippy reads a configuration file by.
    const NAMES: [&str; 2] = ["clippy.toml", ".clippy.toml"];

    /// Adds each configuration file among `entries`, those of the directory `dir`, by `path`, the
    /// directory's under `source/`, empty for `source/` itself; the workspace's own is none.
    fn add(&mut self, dir: &Path, path: &str, entries: &[DirEntry]) {
        for name in Self::NAMES {
            let own = if path.is_empty() {
                name.to_owned()
            } else {
                format!("{path}/{name}")
            };
            let held = entries
                .iter()
                .any(|entry| entry.kind == EntryKind::File && entry.name == name);
            if held && own != Self::NAMES[0] {
                self.own.insert(own, read(dir.join(name).to_str().unwrap()));
            }
        }
    }
}

impl Workspace {
    /// The workspace this crate is of.
    pub(crate) fn read() -> Self {
        Self::under(source())
    }

    /// The workspace whose `source/` directory is `source`. Its crates, by their packages' names:
    /// each directory of `crates/` and `checks/` that holds a `Cargo.toml`, at any depth of the
    /// groups; the walk goes on into a crate's directory, so a test finds a crate that one holds,
    /// and takes each of Clippy's files of a directory it passes.
    fn under(source: &Path) -> Self {
        let text = |path: &str| read(source.join(path).to_str().unwrap());
        let mut clippy = ClippyFiles {
            workspace: text("clippy.toml"),
            own: BTreeMap::new(),
        };
        clippy.add(source, "", &DirEntries::read(source).unwrap());
        let mut found = Vec::new();
        let mut dirs = vec![source.join("crates"), source.join("checks")];
        while let Some(dir) = dirs.pop() {
            let entries = DirEntries::read(&dir).unwrap();
            // Joined by `/` on every OS, as a source file's path is.
            let path: Vec<&str> = dir
                .strip_prefix(source)
                .unwrap()
                .components()
                .map(|part| part.as_os_str().to_str().unwrap())
                .collect();
            let path = path.join("/");
            clippy.add(&dir, &path, &entries);
            if entries.iter().any(|inner| inner.name == "Cargo.toml") {
                let manifest =
                    CargoManifest::parse(&read(dir.join("Cargo.toml").to_str().unwrap()));
                found.push(Crate {
                    dir_name: dir.file_name().unwrap().to_str().unwrap().to_owned(),
                    path,
                    name: manifest.name().to_owned(),
                    manifest,
                });
            }
            let own = ["src", "tests", "benches", "examples"];
            dirs.extend(
                entries
                    .iter()
                    .filter(|entry| entry.kind == EntryKind::Dir)
                    .filter(|entry| !own.iter().any(|name| entry.name == *name))
                    .map(|entry| dir.join(&entry.name)),
            );
        }
        found.sort_unstable_by(|a, b| a.name.cmp(&b.name));
        Self {
            source: source.to_owned(),
            crates: found,
            root: WorkspaceManifest::parse(&text("Cargo.toml")),
            cargo_config: CargoConfig::parse(&text(".cargo/config.toml")),
            clippy,
            sources: OnceLock::new(),
        }
    }

    pub(crate) fn crates(&self) -> &[Crate] {
        &self.crates
    }

    /// The workspace's own manifest, `source/Cargo.toml`.
    pub(crate) const fn root(&self) -> &WorkspaceManifest {
        &self.root
    }

    /// The workspace's `source/.cargo/config.toml`.
    pub(crate) const fn cargo_config(&self) -> &CargoConfig {
        &self.cargo_config
    }

    pub(crate) const fn clippy(&self) -> &ClippyFiles {
        &self.clippy
    }

    /// The crate of the directory `dir`, under `source/crates/`.
    pub(crate) fn crate_at(&self, dir: &str) -> &Crate {
        let path = format!("crates/{dir}");
        self.crates
            .iter()
            .find(|krate| krate.path == path)
            .unwrap_or_else(|| panic!("no crate at {path}"))
    }

    /// Each Rust source file of the workspace's crates and checks, by its path under `source/`,
    /// with its text.
    pub(crate) fn sources(&self) -> &[SourceFile] {
        self.sources.get_or_init(|| {
            let mut read = Vec::new();
            for dir_name in ["crates", "checks"] {
                for mut file in SourceFiles::under(&self.source.join(dir_name)) {
                    file.path = format!("{dir_name}/{}", file.path);
                    read.push(file);
                }
            }
            // Each file's pass on every core, so the rules that read its findings wait for none.
            Parallel::map(read.len(), |at| {
                read[at].findings();
            });
            read
        })
    }

    /// The sources of `krate`, of the workspace's.
    pub(crate) fn sources_of<'a>(
        &'a self,
        krate: &'a Crate,
    ) -> impl Iterator<Item = &'a SourceFile> {
        let dir = format!("{}/", krate.path);
        self.sources()
            .iter()
            .filter(move |file| file.path.starts_with(&dir))
    }

    /// The crate that holds the source file at `path`, under `source/`: the deepest whose
    /// directory holds it.
    pub(crate) fn holder(&self, path: &str) -> Option<&Crate> {
        holder(&self.crates, path).map(|at| &self.crates[at])
    }

    /// The crates the code of each of its crates names, in their order: those of each source
    /// that no crate nested in its directory holds.
    pub(crate) fn named_by_crate(&self) -> Vec<NamedCrates> {
        let mut named: Vec<NamedCrates> = (self.crates.iter())
            .map(|_| NamedCrates::default())
            .collect();
        for file in self.sources() {
            if let Some(at) = holder(&self.crates, &file.path) {
                named[at].extend([&file.findings().named]);
            }
        }
        named
    }
}

/// The index in `crates` of the crate that holds the source file at `path`, under `source/`: the
/// deepest whose directory holds it.
pub(crate) fn holder(crates: &[Crate], path: &str) -> Option<usize> {
    let holds = |krate: &Crate| {
        path.strip_prefix(krate.path.as_str())
            .is_some_and(|rest| rest.starts_with('/'))
    };
    crates
        .iter()
        .enumerate()
        .filter(|(_, krate)| holds(krate))
        .max_by_key(|(_, krate)| krate.path.len())
        .map(|(at, _)| at)
}

#[test]
fn a_workspace_reads_its_crates_and_each_of_clippys_files_its_walk_passes() {
    // A crate in a group and a check, with one of Clippy's files beside the workspace's own, in
    // the group, in the check and in a crate's sources, which Clippy reads for no crate.
    let dir = TestDir::new();
    dir.write(
        "Cargo.toml",
        "[workspace]\ndefault-members = [\"checks/a\"]\n",
    );
    dir.write(
        ".cargo/config.toml",
        "[alias]\nrun-a = [\"run\", \"-p\", \"a\"]\n",
    );
    dir.write("clippy.toml", "shared");
    dir.write(".clippy.toml", "dotted");
    dir.write("crates/g/.clippy.toml", "group");
    dir.write("crates/g/x/Cargo.toml", "[package]\nname = \"x\"\n");
    dir.write("crates/g/x/src/clippy.toml", "unread");
    dir.write("checks/a/Cargo.toml", "[package]\nname = \"a\"\n");
    dir.write("checks/a/clippy.toml", "check");
    let workspace = Workspace::under(dir.root());
    let crates: Vec<(&str, &str)> = (workspace.crates().iter())
        .map(|krate| (krate.name.as_str(), krate.path.as_str()))
        .collect();
    assert_eq!(crates, [("a", "checks/a"), ("x", "crates/g/x")]);
    assert_eq!(workspace.clippy().workspace, "shared");
    let own: Vec<(&str, &str)> = (workspace.clippy().own.iter())
        .map(|(path, text)| (path.as_str(), text.as_str()))
        .collect();
    let expected = [
        (".clippy.toml", "dotted"),
        ("checks/a/clippy.toml", "check"),
        ("crates/g/.clippy.toml", "group"),
    ];
    assert_eq!(own, expected);
    assert_eq!(workspace.root().default_members(), ["checks/a"]);
    assert_eq!(workspace.cargo_config().packages_of("run-a"), ["a"]);
}
