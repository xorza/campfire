use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::iter;
use std::sync::Arc;

use campfire_capabilities::{PackageContent, Release};
use campfire_codec::TomlTable;
use campfire_common::DeclaredName;
use campfire_declarations::{ScriptAt, SourceKind, SourcePackage};
use campfire_mode::ModeData;
use campfire_package_format::{ContentError, PackageFiles};
use campfire_script::{DataTree, ScriptApi, ScriptHost, ScriptId, ScriptUses};
use campfire_sim::Capability;
use campfire_units::ScriptBook;
use campfire_values::PackageIndex;
use campfire_values::PackageName;
use campfire_values::PackagePath;
use campfire_values::ScriptSource;

use crate::data_override::DataOverride;
use crate::dependent::{Dependent, DependentKind, OpenedDependent};
use crate::error::LoadError;
use crate::error::load_problem::LoadProblem;
use crate::files::bot_list::{BotData, BotList};
use crate::files::mode_file::ModeFile;
use crate::files::mode_manifest::ModeManifest;
use crate::files::script_list::ScriptOrder;
use crate::files::units_file::UnitsFile;
use crate::package::{Package, PackageParts};
use crate::package_view::{PackageView, ViewKind};

/// A mode and the packages it depends on, read and parsed, its scripts compiled: what it is on
/// any of its maps, which `ModeRead` reads once and each map's load shares, as an import checks
/// each map it wrote.
#[derive(Debug)]
pub(crate) struct ModeBase {
    pub(crate) mode: Package,
    pub(crate) manifest: ModeManifest,
    /// The script API its scripts were read against, which the load checks them by.
    pub(crate) api: ScriptApi,
    /// The scripts it runs, in order, and which is its own.
    pub(crate) list: ScriptOrder,
    /// The package that holds each script of `list`, in its order, resolved once as the read
    /// checked it.
    list_packages: Vec<PackageIndex>,
    /// The bots it names, by name.
    pub(crate) bots: BotList,
    /// The package that holds each bot's script, by the bot's name.
    bot_packages: BTreeMap<DeclaredName, PackageIndex>,
    /// The data file of each bot of one, by the bot's name, each file read once.
    pub(crate) bot_data: BTreeMap<DeclaredName, Arc<DataTree>>,
    pub(crate) data: ModeData,
    /// The mode's actions, modifiers, unit types and item types.
    pub(crate) content: PackageContent,
    /// In the order of their names in the mode's manifest.
    pub(crate) dependencies: Vec<Dependent>,
    /// The hooks each script defines, as the load read them, in the order a match compiles them.
    pub(crate) scripts: ScriptBook,
    /// What each script uses of the data, in the same order.
    pub(crate) uses: ScriptUses,
    pub(crate) overrides: Vec<DataOverride>,
}

impl ModeBase {
    /// The mode of `files`, whose manifest is `manifest`, with each package its manifest names in
    /// `dependencies`, in the order of their names: its data read and laid, its unit types read,
    /// its scripts compiled. Of each package's files it keeps the reader alone.
    pub(crate) fn read(
        files: PackageFiles,
        manifest: ModeManifest,
        dependencies: Vec<(PackageName, PackageFiles)>,
    ) -> Result<Self, LoadError> {
        let mut parser = ScriptHost::new(manifest.script_limits.per_call());
        let api = Release::bind_script_api(&mut parser);
        let name = manifest.header.name.clone();
        let fail = |problem| LoadError::of(&name, problem);
        if PackageIndex::dependency(dependencies.len()).is_none() {
            return Err(fail(LoadProblem::TooManyPackages));
        }
        let mode_data = ModeFile::path();
        let own: TomlTable = files
            .read_data(&mode_data)
            .map_err(LoadProblem::Content)
            .map_err(fail)?;
        let units_data = UnitsFile::path();
        let units: UnitsFile = files
            .read_data(&units_data)
            .map_err(LoadProblem::Content)
            .map_err(fail)?;
        let parts = PackageParts::read(&files, &manifest.header, &parser, &api)?;
        let mut opened: Vec<OpenedDependent> = dependencies
            .into_iter()
            .map(|(name, files)| Dependent::open(name, files))
            .collect::<Result<_, _>>()?;
        Self::check_needs(&manifest, &opened).map_err(fail)?;
        let mut overrides = Vec::new();
        let laid = Self::lay_data(own, &manifest.header.name, &mut opened, &mut overrides);
        let ModeFile {
            scripts: list,
            bots,
            defaults,
            data,
            mut content,
        } = laid
            .read()
            .map_err(|error| ContentError::Data {
                path: mode_data,
                error,
            })
            .map_err(LoadProblem::Content)
            .map_err(fail)?;
        content.units = units
            .read(&defaults)
            .map_err(|error| ContentError::Data {
                path: units_data,
                error,
            })
            .map_err(LoadProblem::Content)
            .map_err(fail)?;
        let dependencies: Vec<Dependent> = opened
            .into_iter()
            .map(|opened| opened.read(&parser, &api, &defaults))
            .collect::<Result<_, _>>()?;
        let list_packages = list
            .iter()
            .map(|source| Self::holder(&dependencies, source))
            .collect::<Result<_, _>>()
            .map_err(fail)?;
        let bot_packages = bots
            .iter()
            .map(|(name, bot)| Ok((name.clone(), Self::holder(&dependencies, &bot.script)?)))
            .collect::<Result<_, _>>()
            .map_err(fail)?;
        let bot_data = Self::bot_data(&files, &bots).map_err(fail)?;
        let mode = Package::new(manifest.header.clone(), parts, files);
        let dependents = dependencies.iter().map(|dependent| &dependent.package);
        let scripts = Self::read_hooks(iter::once(&mode).chain(dependents.clone()), &api);
        let uses = Self::read_uses(iter::once(&mode).chain(dependents));
        Ok(Self {
            mode,
            manifest,
            api,
            list,
            list_packages,
            bots,
            bot_packages,
            bot_data,
            data,
            content,
            dependencies,
            scripts,
            uses,
            overrides,
        })
    }

    /// The data file of each bot of `bots` that names one, of the mode's package's `files`, each
    /// file decoded once however many bots name it; a file that does not read as data is
    /// refused.
    fn bot_data(
        files: &PackageFiles,
        bots: &BotList,
    ) -> Result<BTreeMap<DeclaredName, Arc<DataTree>>, LoadProblem> {
        let mut read: BTreeMap<&PackagePath, Arc<DataTree>> = BTreeMap::new();
        let mut trees = BTreeMap::new();
        for (name, bot) in bots {
            let Some(path) = &bot.data else {
                continue;
            };
            let tree = match read.entry(path) {
                Entry::Occupied(held) => Arc::clone(held.get()),
                Entry::Vacant(vacant) => {
                    let tree = files.read_data(path).map_err(LoadProblem::Content)?;
                    Arc::clone(vacant.insert(Arc::new(tree)))
                }
            };
            trees.insert(name.clone(), tree);
        }
        Ok(trees)
    }

    /// The package that holds `source`, a script of the mode's list or of a bot: the mode's own,
    /// or the rules package of `dependencies` that `source` names; a name of no rules package
    /// of them is refused.
    fn holder(
        dependencies: &[Dependent],
        source: &ScriptSource,
    ) -> Result<PackageIndex, LoadProblem> {
        let Some(name) = source.package() else {
            return Ok(PackageIndex::MODE);
        };
        let at = dependencies.iter().position(|dependent| {
            dependent.package.header.name == *name && matches!(dependent.kind, DependentKind::Rules)
        });
        let at = at.ok_or_else(|| LoadProblem::ScriptPackage(name.clone()))?;
        Ok(PackageIndex::dependency(at).expect("the read checked the package count"))
    }

    /// The mode's own package.
    pub(crate) const fn mode(&self) -> PackageView<'_> {
        PackageView {
            index: PackageIndex::MODE,
            package: &self.mode,
            content: &self.content,
            kind: ViewKind::Mode,
        }
    }

    /// Every one of its packages, the mode's first, then each it depends on, in the order of
    /// their names in its manifest.
    pub(crate) fn packages(&self) -> impl Iterator<Item = PackageView<'_>> {
        let dependents = self
            .dependencies
            .iter()
            .enumerate()
            .map(|(at, dependent)| PackageView {
                index: PackageIndex::dependency(at).expect("the read checked the package count"),
                package: &dependent.package,
                content: &dependent.content,
                kind: match &dependent.kind {
                    DependentKind::Avatar(avatar) => ViewKind::Avatar(avatar),
                    DependentKind::Loadout => ViewKind::Loadout,
                    DependentKind::Rules => ViewKind::Rules,
                },
            });
        iter::once(self.mode()).chain(dependents)
    }

    /// Its package at `index`, a place its books or its list gave.
    pub(crate) fn package(&self, index: PackageIndex) -> PackageView<'_> {
        self.packages()
            .nth(usize::from(index))
            .expect("a place of one of the mode's packages")
    }

    /// Each script of its list, in its order, by the package that holds it.
    pub(crate) fn listed(&self) -> impl ExactSizeIterator<Item = ScriptAt<'_>> {
        let listed = self.list.iter().zip(&self.list_packages);
        listed.map(|(source, &package)| ScriptAt {
            package,
            path: source.path(),
        })
    }

    /// The paths of the scripts of its list that the package at `package` holds.
    pub(crate) fn listed_in(&self, package: PackageIndex) -> impl Iterator<Item = &PackagePath> {
        self.listed()
            .filter(move |listed| listed.package == package)
            .map(|listed| listed.path)
    }

    /// Its bots whose script the package at `package` holds.
    pub(crate) fn bots_in(&self, package: PackageIndex) -> impl Iterator<Item = &BotData> {
        let held = self
            .bots
            .iter()
            .filter(move |(name, _)| self.bot_packages[*name] == package);
        held.map(|(_, bot)| bot)
    }

    /// Each script of its list, in its order, by its place among the scripts a match compiles;
    /// the load checked that its package holds each.
    pub(crate) fn list_ids(&self) -> Vec<ScriptId> {
        self.listed()
            .map(|listed| self.script_id(listed.package, listed.path))
            .collect()
    }

    /// The script of each of its bots, by the bot's name and its place among the scripts a
    /// match compiles; the load checked that its package holds each.
    pub(crate) fn bot_scripts(&self) -> BTreeMap<DeclaredName, ScriptId> {
        let scripts = self.bots.iter().map(|(name, bot)| {
            let id = self.script_id(self.bot_packages[name], bot.script.path());
            (name.clone(), id)
        });
        scripts.collect()
    }

    /// The place among the scripts a match compiles of the script at `path` of the package at
    /// `holder`: past every script of the packages before it.
    fn script_id(&self, holder: PackageIndex, path: &PackagePath) -> ScriptId {
        let before = self.packages().take(usize::from(holder));
        let before: usize = before.map(|view| view.package.scripts.len()).sum();
        let at = self
            .package(holder)
            .package
            .script_index(path)
            .expect("the load checked each script of the mode's list and its bots");
        ScriptId::nth(before + at)
    }

    /// Its packages as its books are built from them, the mode's then each dependency's.
    pub(crate) fn book_packages(&self) -> Vec<SourcePackage<'_>> {
        let packages = self.packages().map(|view| SourcePackage {
            name: view.package.header.name.as_str(),
            units: &view.content.units,
            content: &view.content.sections,
            kind: match view.kind {
                ViewKind::Mode => SourceKind::Mode,
                ViewKind::Avatar(avatar) => SourceKind::Avatar(&avatar.unit),
                ViewKind::Loadout => SourceKind::Loadout,
                ViewKind::Rules => SourceKind::Rules,
            },
            scripts: view
                .package
                .scripts
                .iter()
                .map(|script| &script.path)
                .collect(),
        });
        packages.collect()
    }

    /// Refuses a mode of `manifest` that lacks what a rules package of `dependencies` needs: a
    /// capability, or tick rates within its own (03-game-scripting.md, A rules package states
    /// what it needs).
    fn check_needs(
        manifest: &ModeManifest,
        dependencies: &[OpenedDependent],
    ) -> Result<(), LoadProblem> {
        for dependent in dependencies {
            let Some(needs) = dependent.needs() else {
                continue;
            };
            let package = dependent.name();
            let lacks = |capability: &&Capability| !manifest.capabilities.contains(**capability);
            if let Some(&capability) = needs.capabilities.iter().find(lacks) {
                return Err(LoadProblem::RulesCapability {
                    package: package.clone(),
                    capability,
                });
            }
            if needs
                .tick_hz
                .is_some_and(|bounds| !bounds.holds(manifest.tick_hz))
            {
                return Err(LoadProblem::RulesRate(package.clone()));
            }
        }
        Ok(())
    }

    /// The mode's data `own`, of the mode `mode`, laid over the data of each rules package of
    /// `dependencies` in their order, each over the ones before it, as the last loaded wins
    /// (03-game-scripting.md, Overrides by load order); each record more than one package gives
    /// goes to `overrides`, with the package whose value stays. The laid data reads as the mode's
    /// `data/mode.toml`, so a field of a rules package's data that does not read fails as that
    /// file.
    fn lay_data(
        own: TomlTable,
        mode: &PackageName,
        dependencies: &mut [OpenedDependent],
        overrides: &mut Vec<DataOverride>,
    ) -> TomlTable {
        let rules = dependencies.iter_mut().filter_map(|dependent| {
            let data = dependent.take_rules_data()?;
            Some((dependent.name(), data))
        });
        let layers = rules.chain(iter::once((mode, own)));
        let mut laid: Option<TomlTable> = None;
        for (by, mut table) in layers {
            if let Some(below) = laid.take() {
                let records = table.lay_over(below);
                overrides.extend(records.into_iter().map(|record| DataOverride {
                    record,
                    by: by.clone(),
                }));
            }
            laid = Some(table);
        }
        laid.expect("the mode's own data lies last")
    }

    /// The hooks of `api` each script of `packages` defines, in the order a match compiles them:
    /// the mode's scripts, then each dependency's, each package's in the order of their paths.
    fn read_hooks<'p>(
        packages: impl IntoIterator<Item = &'p Package>,
        api: &ScriptApi,
    ) -> ScriptBook {
        let mut book = ScriptBook::new(api.hooks().iter().map(|status| status.hook));
        for script in packages.into_iter().flat_map(|package| &package.scripts) {
            let functions = script.facts.functions.iter();
            book.push(functions.map(|function| (function.name.as_str(), function.params)));
        }
        book
    }

    /// What each script of `packages` uses of the data, in the order a match compiles them.
    fn read_uses<'p>(packages: impl IntoIterator<Item = &'p Package>) -> ScriptUses {
        let mut uses = ScriptUses::default();
        for script in packages.into_iter().flat_map(|package| &package.scripts) {
            uses.push(&script.facts);
        }
        uses
    }
}
