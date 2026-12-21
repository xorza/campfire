use std::collections::BTreeMap;
use std::path::Path;

use campfire_common::{ErrorReport, MapName, PackageFingerprint};
use campfire_package::{ModeRead, StoreError};
use campfire_package_disk::{PackageWriter, WriteError, WrittenPackage};
use campfire_package_format::{ContentError, FileIndex, PackageFiles, PackageFinder};
use campfire_store::DurableDir;
use campfire_values::PackagePath;
use serde::{Deserialize, Serialize};

use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::install::Install;
use crate::zero_hour::install::game_version::GameVersion;
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::map::map_bridge_counts::MapBridgeCounts;
use crate::zero_hour::map::road_pieces::RoadPieces;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::write::game_write::GameWrite;
use crate::zero_hour::write::rules_package::{self, RULES_FILES};

pub(crate) mod archive_path;
pub(crate) mod client;
pub(crate) mod error;
pub(crate) mod format;
pub(crate) mod install;
pub(crate) mod looks;
pub(crate) mod loss;
pub(crate) mod map;
pub(crate) mod modifiers;
pub(crate) mod rules;
pub(crate) mod stages;
pub(crate) mod types;
pub(crate) mod write;

/// What an import wrote: the packages' fingerprints, each map, by name, which loads, the road
/// pieces each map draws, the bridges each lays, and what it does not hold of the install, each
/// loss once, as its stage met it, in the order of the work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Imported {
    /// The imported package's.
    pub fingerprint: PackageFingerprint,
    /// The rules package's, beside it.
    pub rules: PackageFingerprint,
    pub maps: Vec<MapName>,
    pub roads: BTreeMap<MapName, RoadPieces>,
    pub bridges: BTreeMap<MapName, MapBridgeCounts>,
    pub losses: Vec<ImportLoss>,
}

/// The two packages an import wrote, found by their fingerprints.
#[derive(Debug, Clone, Copy)]
struct WrittenPackages<'a> {
    rules: &'a WrittenPackage,
    game: &'a WrittenPackage,
}

impl PackageFinder for WrittenPackages<'_> {
    fn find(&self, fingerprint: PackageFingerprint) -> Result<Option<PackageFiles>, ContentError> {
        let written = [self.rules, self.game]
            .into_iter()
            .find(|package| package.fingerprint == fingerprint);
        written
            .map(|package| PackageFiles::read(Box::new(package.source.clone())))
            .transpose()
    }
}

/// A Zero Hour install, read as the game reads it and of a version the importer knows, which it
/// imports into a package.
#[derive(Debug)]
pub struct ZeroHour {
    install: Install,
    version: &'static GameVersion,
}

impl ZeroHour {
    /// The install under `root`, refused unless its archives are a version the importer knows.
    pub fn open(root: &Path) -> Result<Self, ZeroHourError> {
        Self::open_among(root, GameVersion::KNOWN)
    }

    /// The install under `root`, refused unless its archives are a version of `known`.
    fn open_among(root: &Path, known: &'static [GameVersion]) -> Result<Self, ZeroHourError> {
        let install = Install::open(root)?;
        let version = GameVersion::identify(&install.hashed()?, known)?;
        Ok(Self { install, version })
    }

    /// The version of the install.
    pub const fn version(&self) -> &'static GameVersion {
        self.version
    }

    /// Writes the new directory `out` of two packages: the rules package as the importer ships
    /// it, `zero-hour/`, and the install's, `game/`, a mode that depends on it; their
    /// fingerprints. Each map the game lists becomes `map/<name>/` and `client/maps/<name>/` of
    /// the install's, its name its directory's, and every template its objects name a unit type of
    /// `data/units.toml`; each texture becomes a KTX2 file of `client/textures/`, at its path in
    /// the archives.
    pub fn write(&self, out: &Path) -> Result<Imported, ZeroHourError> {
        DurableDir::create_new(out).map_err(WriteError::CreateDir)?;
        let rules = Self::write_rules(&out.join(Self::RULES))?;
        let game = ZeroHourRules::read(&self.install)?;
        let written = GameWrite::new(&self.install, &game, &out.join(Self::GAME))?.write()?;
        // The engine's own load of each map, or of the mode alone for a game that lists none, is
        // the check of what the import wrote, so it repeats none of the load's game; it reads the
        // files the writers kept, found by their fingerprints, as a client's store finds them,
        // and none back from the directory.
        let load = |map: Option<&MapName>, error| {
            let error = Box::new(error);
            match map {
                Some(map) => ZeroHourError::Load {
                    map: map.clone(),
                    error,
                },
                None => ZeroHourError::LoadMode { error },
            }
        };
        let packages = WrittenPackages {
            rules: &rules,
            game: &written.package,
        };
        let game = written.package.fingerprint;
        let read = match ModeRead::found(&packages, game, &[rules.fingerprint]) {
            Ok(read) => read,
            // A read that fails fails every map's load, so its error names the first.
            Err(StoreError::Load(error)) => return Err(load(written.maps.first(), error)),
            Err(
                lost @ (StoreError::UnknownMode
                | StoreError::DependencyCount
                | StoreError::MissingDependency(_)),
            ) => panic!(
                "the import finds the two packages it wrote: {}",
                ErrorReport::of(&lost)
            ),
        };
        if written.maps.is_empty() {
            read.on(None).map_err(|error| load(None, error))?;
        }
        for map in &written.maps {
            read.on(Some(map)).map_err(|error| load(Some(map), error))?;
        }
        Ok(Imported {
            fingerprint: written.package.fingerprint,
            rules: rules.fingerprint,
            maps: written.maps,
            roads: written.roads,
            bridges: written.bridges,
            losses: written.losses,
        })
    }
}

impl ZeroHour {
    /// The directory of the rules package, and of the install's, in an import's.
    pub const RULES: &'static str = rules_package::RULES;
    pub const GAME: &'static str = "game";

    /// The version of what `write` writes from an install: raised with each change of its output,
    /// as a check keeps an import of the same install and version and writes nothing
    /// (09-zero-hour.md, A check keeps an unchanged import).
    pub const OUTPUT_VERSION: u32 = 343;

    /// Writes the rules package into the new directory `dir`; the package, whose fingerprint is
    /// `rules_fingerprint`'s.
    fn write_rules(dir: &Path) -> Result<WrittenPackage, ZeroHourError> {
        let mut writer = PackageWriter::create(dir)?;
        for (path, bytes) in RULES_FILES {
            writer.write(fixed(path), bytes)?;
        }
        let written = writer.finish()?;
        debug_assert_eq!(
            written.fingerprint,
            Self::rules_fingerprint(),
            "the rules' index is its files'"
        );
        Ok(written)
    }

    /// The fingerprint of the rules package this importer writes, read from the index the
    /// workspace keeps of its files, so a kept import of other rules is known without a write
    /// (09-zero-hour.md, A check keeps an unchanged import).
    pub fn rules_fingerprint() -> PackageFingerprint {
        let index = include_bytes!("../../../../../packages/zero-hour/package.index");
        FileIndex::decode(index)
            .expect("the workspace's index of the rules decodes")
            .fingerprint()
    }
}

/// The path `text` of a file the import writes by a name of its own.
fn fixed(text: &str) -> PackagePath {
    PackagePath::parse(text).expect("the import's own paths are package paths")
}

#[cfg(test)]
pub(crate) mod samples;

#[cfg(test)]
mod tests;
