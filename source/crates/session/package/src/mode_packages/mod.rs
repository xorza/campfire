use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::sync::Arc;

use campfire_capabilities::{Books, PackageContent, PackageScript, Release};
use campfire_common::{DeclaredName, MapName, PackageFingerprint};
use campfire_mode::{MapData, ModeData, ModeParam};
use campfire_package_format::{ContentError, PackageFinder, PackagePlace};
use campfire_script::{DataTree, ModeScripts, ScriptId};
use campfire_sim::MatchRate;
use campfire_units::HeightGrid;

use crate::data_override::DataOverride;
use crate::dependent::Dependent;
use crate::error::load_problem::LoadProblem;
use crate::error::{LoadError, StoreError};
use crate::files::map_file::MapFile;
use crate::files::mode_manifest::ModeManifest;
use crate::mode_packages::load_check::LoadCheck;
use crate::mode_packages::mode_base::ModeBase;
use crate::mode_packages::mode_parts::ModeParts;
use crate::mode_packages::mode_read::ModeRead;
use crate::package_view::PackageView;

mod load_check;
pub(crate) mod mode_base;
pub(crate) mod mode_parts;
pub(crate) mod mode_read;

/// A mode and the packages it depends on, read and checked: what a match of the mode loads.
#[derive(Debug)]
pub struct ModePackages {
    /// What it is on any of its maps, which each map's load shares.
    base: Arc<ModeBase>,
    /// Each script of its list, in its order, by its place among the scripts a match compiles.
    list_ids: Vec<ScriptId>,
    /// The script of each of its bots, by the bot's name.
    bot_scripts: BTreeMap<DeclaredName, ScriptId>,
    /// The books its load built, at the fastest rate, kept for what reads their names alone, as
    /// a book's rate changes no name.
    load_books: Arc<Books>,
    /// The name of the map it loaded, which its session plays.
    map_name: MapName,
    map: MapData,
    /// The map's height grid, `map/<name>/heights.bin`, when it has one.
    heights: Option<HeightGrid>,
    /// The map's data file, `map/<name>/data.toml`, when it has one, read once as the map loaded.
    map_data: Option<Arc<DataTree>>,
}

/// A bot a mode names, as a match runs it: its script, by its place among the scripts a match
/// compiles, the period of its think, its params, which lie over the mode's, and its data file,
/// read once as the mode loaded.
#[derive(Debug, Clone, Copy)]
pub struct ModeBot<'a> {
    pub script: ScriptId,
    pub think_ms: NonZeroU32,
    pub params: &'a BTreeMap<DeclaredName, ModeParam>,
    pub data: Option<&'a Arc<DataTree>>,
}

impl ModePackages {
    pub fn fingerprint(&self) -> PackageFingerprint {
        self.base.mode.fingerprint()
    }

    /// The fingerprints of its dependencies, in the order of their names in its manifest.
    pub fn dependency_fingerprints(
        &self,
    ) -> impl ExactSizeIterator<Item = PackageFingerprint> + '_ {
        self.base
            .dependencies
            .iter()
            .map(|dependent| dependent.package.fingerprint())
    }

    /// The mode on any of its maps, which it loaded on its own.
    pub fn read(&self) -> ModeRead {
        ModeRead::of(Arc::clone(&self.base))
    }

    pub fn manifest(&self) -> &ModeManifest {
        &self.base.manifest
    }

    pub fn data(&self) -> &ModeData {
        &self.base.data
    }

    /// The mode's actions, modifiers, unit types and item types.
    pub fn content(&self) -> &PackageContent {
        &self.base.content
    }

    /// The mode's own package.
    pub fn mode(&self) -> PackageView<'_> {
        self.base.mode()
    }

    /// Every one of its packages, the mode's first, then each it depends on, in the order of
    /// their names in its manifest.
    pub fn packages(&self) -> impl Iterator<Item = PackageView<'_>> {
        self.base.packages()
    }

    /// The books of a match of its packages at `rate`, a rate within the manifest's range. The
    /// load built them at the fastest rate the range allows, where every time counts the most
    /// ticks, so they build at every rate a session may choose.
    pub fn books(&self, rate: MatchRate) -> Books {
        assert!(
            self.base.manifest.tick_hz.contains(rate.hz()),
            "a session's rate is within the manifest's range"
        );
        let engine_tags = Release::engine_tags();
        Release::books(&self.parts().book_input(rate, engine_tags))
            .expect("the load built the books at the fastest rate")
    }

    /// The books its load built, at the fastest rate, for what reads their names alone, as a
    /// bot's script does: a book's rate changes its times, never its names.
    pub const fn load_books(&self) -> &Arc<Books> {
        &self.load_books
    }

    /// Every script of its packages, in the order a match compiles them, which numbers each at
    /// its place, as its book of hooks holds it; the load parsed each one.
    pub fn scripts(&self) -> Vec<PackageScript<'_>> {
        let scripts = self.packages().flat_map(|view| &view.package.scripts);
        scripts
            .map(|script| PackageScript {
                path: &script.path,
                source: &script.source,
            })
            .collect()
    }

    /// The bot `name`: its script, by its place among the scripts a match compiles, the period of
    /// its think, and its params; none for a bot the mode does not name.
    pub fn bot(&self, name: &DeclaredName) -> Option<ModeBot<'_>> {
        let bot = self.base.bots.get(name)?;
        Some(ModeBot {
            script: self.bot_scripts[name],
            think_ms: bot.think_ms,
            params: &bot.params,
            data: self.base.bot_data.get(name),
        })
    }

    /// The scripts the mode's list names, in its order, each by its place among the scripts a
    /// match compiles.
    pub fn mode_scripts(&self) -> ModeScripts {
        ModeScripts::new(self.list_ids.iter().copied(), self.base.list.mode())
    }

    /// What its books are built from.
    fn parts(&self) -> ModeParts<'_> {
        ModeParts {
            base: &self.base,
            map: &self.map,
            heights: self.heights.as_ref(),
        }
    }

    /// The name of the map it loaded.
    pub const fn map_name(&self) -> &MapName {
        &self.map_name
    }

    pub const fn map(&self) -> &MapData {
        &self.map
    }

    /// The map's height grid, when it has one.
    pub const fn heights(&self) -> Option<&HeightGrid> {
        self.heights.as_ref()
    }

    /// The map's data file, when it has one.
    pub const fn map_data(&self) -> Option<&Arc<DataTree>> {
        self.map_data.as_ref()
    }

    /// The packages it depends on, in the order of their names in its manifest.
    pub fn dependencies(&self) -> &[Dependent] {
        &self.base.dependencies
    }

    /// The mode at `place` on its map `map`, or its only map when `map` names none, with each
    /// package its manifest names at its path from there, each read once.
    pub fn at(place: &impl PackagePlace, map: Option<&MapName>) -> Result<Self, LoadError> {
        ModeRead::at(place)?.on(map)
    }

    /// The mode of the fingerprint `mode` that `finder` holds on its map `map`, with each
    /// dependency its manifest names by the fingerprint of the same place in `dependencies`, as a
    /// verifier holds them.
    pub fn found(
        finder: &impl PackageFinder,
        mode: PackageFingerprint,
        map: &MapName,
        dependencies: &[PackageFingerprint],
    ) -> Result<Self, StoreError> {
        ModeRead::found(finder, mode, dependencies)?
            .on(Some(map))
            .map_err(StoreError::Load)
    }

    /// The mode `base` on its map `map`, or its only map when `map` names none: its map's files
    /// read, the load's checks and books run on them, and only then the mode made, whole.
    pub(crate) fn on_map(base: Arc<ModeBase>, map: Option<&MapName>) -> Result<Self, LoadError> {
        let fail = |problem| LoadError::of(&base.manifest.header.name, problem);
        let files = &base.mode.files;
        let mut maps = Self::maps_of(&base)?;
        let map_name = match map {
            Some(map) if maps.contains(map) => map.clone(),
            Some(map) => return Err(fail(LoadProblem::NoMap(map.clone()))),
            None => match maps.pop() {
                Some(only) if maps.is_empty() => only,
                other => {
                    let named = maps.into_iter().chain(other).collect();
                    return Err(fail(LoadProblem::MapNeeded(named)));
                }
            },
        };
        let MapFile(map) = files
            .read_data(&MapFile::path(&map_name))
            .map_err(LoadProblem::Content)
            .map_err(fail)?;
        let heights = match files.read_binary(&HeightGrid::path(&map_name)) {
            Ok(grid) => Some(grid),
            Err(ContentError::Missing { .. }) => None,
            Err(error) => return Err(fail(LoadProblem::Content(error))),
        };
        let map_data = match files.read_data(&MapFile::data_path(&map_name)) {
            Ok(tree) => Some(Arc::new(tree)),
            Err(ContentError::Missing { .. }) => None,
            Err(error) => return Err(fail(LoadProblem::Content(error))),
        };
        let parts = ModeParts {
            base: &base,
            map: &map,
            heights: heights.as_ref(),
        };
        let load_books = Arc::new(LoadCheck::run(parts)?);
        // The check found each script of the list and of the bots in its package.
        let list_ids = base.list_ids();
        let bot_scripts = base.bot_scripts();
        Ok(Self {
            base,
            list_ids,
            bot_scripts,
            load_books,
            map_name,
            map,
            heights,
            map_data,
        })
    }

    /// The names of the maps of the mode `base`: each directory `map/<name>/` that holds a
    /// `map.toml`, in order; one whose name no map can have is refused.
    fn maps_of(base: &ModeBase) -> Result<Vec<MapName>, LoadError> {
        let refused = |name: &str| {
            let problem = LoadProblem::MapDirName(name.to_owned());
            LoadError::of(&base.manifest.header.name, problem)
        };
        let index = base.mode.files.index();
        (index.paths().filter_map(MapFile::map_of))
            .map(|name| MapName::parse(name).ok_or_else(|| refused(name)))
            .collect()
    }

    /// Each record of mode data more than one of its packages gives, with the package whose value
    /// the mode takes, in the order the load laid them.
    pub fn overrides(&self) -> &[DataOverride] {
        &self.base.overrides
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use campfire_capabilities::Release;
    use campfire_sim::MatchRate;
    use campfire_values::PackagePath;

    use std::sync::Arc;

    use crate::mode_packages::ModePackages;

    impl ModePackages {
        /// Writes the script at `path` of the mode's own package as `source`, past the load's
        /// check of it, as a fault of that check would let it pass, so a test meets the guards a
        /// match keeps at run time; `source` defines the hooks the load read of the script.
        pub fn write_unchecked(&mut self, path: &PackagePath, source: &str) {
            let base =
                Arc::get_mut(&mut self.base).expect("a test's packages hold their base alone");
            let script = (base.mode.scripts.iter_mut())
                .find(|script| &script.path == path)
                .expect("a script of the mode's own package");
            source.clone_into(&mut script.source);
        }

        /// Every tag its packages name but the engine's, in the order a match declares them,
        /// after the engine's.
        pub fn tag_names(&self) -> Vec<String> {
            let engine_tags = Release::engine_tags();
            let rate = MatchRate::new(self.base.manifest.tick_hz.fastest());
            let types = Release::unit_types(&self.parts().book_input(rate, engine_tags));
            let types = types.expect("the load declared every tag");
            let names = types.tags().names().texts().skip(engine_tags.len());
            names.map(str::to_owned).collect()
        }
    }
}
