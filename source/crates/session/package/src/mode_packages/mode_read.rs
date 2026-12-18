use std::sync::Arc;

use campfire_common::{DeclaredName, MapName, PackageFingerprint};
use campfire_package_format::{ContentError, FileIndex, PackageFiles, PackageFinder, PackagePlace};

use campfire_mode::ModeData;

use crate::error::load_problem::LoadProblem;
use crate::error::{LoadError, PackageRef, StoreError};
use crate::files::manifest::Manifest;
use crate::files::mode_manifest::ModeManifest;
use crate::mode_packages::ModePackages;
use crate::mode_packages::mode_base::ModeBase;
use crate::package_view::PackageView;

/// A mode and each package its manifest names, each read, parsed and compiled once: what loads
/// the mode on any of its maps, as an import checks each map it wrote.
#[derive(Debug)]
pub struct ModeRead {
    /// What the mode is on any map, which each map's load shares.
    base: Arc<ModeBase>,
}

impl ModeRead {
    /// The mode of `base`.
    pub(crate) const fn of(base: Arc<ModeBase>) -> Self {
        Self { base }
    }

    /// The mode at `place` and each package its manifest names at its path from there, each
    /// read once.
    pub fn at(place: &impl PackagePlace) -> Result<Self, LoadError> {
        let fail = |package| move |error| LoadError::new(package, LoadProblem::Content(error));
        let at = PackageRef::Dir(place.dir().to_owned());
        let files = place.files().map_err(fail(at.clone()))?;
        let manifest = Manifest::read_mode(&files, &at)?;
        let dependencies = manifest
            .dependencies
            .iter()
            .map(|(name, dependency)| {
                let files = place
                    .join(&dependency.path)
                    .files()
                    .map_err(fail(PackageRef::Name(name.clone())))?;
                Ok((name.clone(), files))
            })
            .collect::<Result<Vec<_>, LoadError>>()?;
        let base = ModeBase::read(files, manifest, dependencies)?;
        Ok(Self {
            base: Arc::new(base),
        })
    }

    /// The mode of the fingerprint `mode` that `finder` holds, and each dependency its manifest
    /// names by the fingerprint of the same place in `dependencies`, as a verifier holds them.
    pub fn found(
        finder: &impl PackageFinder,
        mode: PackageFingerprint,
        dependencies: &[PackageFingerprint],
    ) -> Result<Self, StoreError> {
        let files = Self::find(finder, mode)
            .map_err(StoreError::Load)?
            .ok_or(StoreError::UnknownMode)?;
        let manifest = Manifest::read_mode(&files, &PackageRef::PackageFingerprint(mode))
            .map_err(StoreError::Load)?;
        if manifest.dependencies.len() != dependencies.len() {
            return Err(StoreError::DependencyCount);
        }
        let dependencies = manifest
            .dependencies
            .keys()
            .zip(dependencies)
            .map(|(name, &fingerprint)| {
                let files = Self::find(finder, fingerprint)
                    .map_err(StoreError::Load)?
                    .ok_or_else(|| StoreError::MissingDependency(name.clone()))?;
                Ok((name.clone(), files))
            })
            .collect::<Result<Vec<_>, StoreError>>()?;
        let base = ModeBase::read(files, manifest, dependencies).map_err(StoreError::Load)?;
        Ok(Self {
            base: Arc::new(base),
        })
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

    pub fn manifest(&self) -> &ModeManifest {
        &self.base.manifest
    }

    pub fn data(&self) -> &ModeData {
        &self.base.data
    }

    /// The names of its maps, in order, each a directory of a `map.toml`; an error for one whose
    /// name no map can have.
    pub fn maps(&self) -> Result<Vec<MapName>, LoadError> {
        ModePackages::maps_of(&self.base)
    }

    /// Whether it names a bot `name`.
    pub fn has_bot(&self, name: &DeclaredName) -> bool {
        self.base.bots.iter().any(|(bot, _)| bot == name)
    }

    /// The mode on its map `map`, or its only map when `map` names none: its map's files read,
    /// and the load's checks run on it, checked as a match loads it. A mode of several maps and
    /// none named fails, its error naming them all.
    pub fn on(&self, map: Option<&MapName>) -> Result<ModePackages, LoadError> {
        ModePackages::on_map(Arc::clone(&self.base), map)
    }

    /// The files of the package of `fingerprint` that `finder` holds, which must still have
    /// that fingerprint; none when it holds none.
    fn find(
        finder: &impl PackageFinder,
        fingerprint: PackageFingerprint,
    ) -> Result<Option<PackageFiles>, LoadError> {
        let fail = |error| {
            LoadError::new(
                PackageRef::PackageFingerprint(fingerprint),
                LoadProblem::Content(error),
            )
        };
        let Some(files) = finder.find(fingerprint).map_err(fail)? else {
            return Ok(None);
        };
        if files.fingerprint() != fingerprint {
            let path = FileIndex::path();
            return Err(fail(ContentError::Changed { path }));
        }
        Ok(Some(files))
    }
}
