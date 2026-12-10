use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use campfire_common::PackageFingerprint;
use campfire_package_format::{
    ContentError, ContentHash, FileIndex, HashedFile, PackageFiles, PackageWalk,
};
use campfire_store::{DurableDir, DurableFile, OutputFile};
use campfire_values::PackagePath;

use crate::error::WriteError;
use crate::package_dir::PackageDir;
use crate::package_writer::kept_source::KeptSource;

pub(crate) mod kept_source;

/// A new package as its builder writes it, an importer or a packer: each file into a new
/// directory, written once with no sync, as the directories on its way are made with none, and
/// its row kept, then the index of the rows, synced, so
/// every file is checked against what was written whenever it is read, and a write a crash cut
/// short is found then. A file whose SHA-256 an earlier file has is its row alone, as the package
/// holds each SHA-256 once (05-protocol-spec.md, A package holds each SHA-256 once). It keeps the
/// bytes of each file a load reads, so its builder checks the package it wrote by a load that
/// reads none of it back.
#[derive(Debug)]
pub struct PackageWriter {
    root: PathBuf,
    rows: PackageWalk,
    /// The SHA-256 of each path taken, of which a file was written for the first of each.
    written: BTreeMap<PackagePath, ContentHash>,
    /// The directories it made, which a file after needs no call to make again.
    dirs: BTreeSet<PathBuf>,
    /// The bytes of each SHA-256 a kept path has.
    kept: BTreeMap<ContentHash, Vec<u8>>,
    /// Each SHA-256 written.
    hashes: BTreeSet<ContentHash>,
}

/// A package as its writer leaves it: its fingerprint, and the files a load of it reads, in
/// memory.
#[derive(Debug)]
pub struct WrittenPackage {
    pub fingerprint: PackageFingerprint,
    pub source: KeptSource,
}

impl PackageWriter {
    /// A writer of the package in the new directory `root`; an error when one is there.
    pub fn create(root: &Path) -> Result<Self, WriteError> {
        DurableDir::create_new(root).map_err(WriteError::CreateDir)?;
        Ok(Self {
            root: root.to_owned(),
            rows: PackageWalk::new(),
            written: BTreeMap::new(),
            dirs: BTreeSet::new(),
            kept: BTreeMap::new(),
            hashes: BTreeSet::new(),
        })
    }

    /// Takes the file at `path` with `bytes`: writes it, and the directories on its way, unless
    /// a file of the same bytes was written before, whose row then names its bytes; an error for
    /// a path taken before. The row is kept once the file is written, so a write refused leaves
    /// none.
    pub fn write(&mut self, path: PackagePath, bytes: &[u8]) -> Result<(), WriteError> {
        if self.rows.contains(&path) {
            return Err(WriteError::Package(ContentError::Repeated(path)));
        }
        let hashed = HashedFile::of(bytes);
        let sha256 = hashed.sha256();
        if !self.hashes.contains(&sha256) {
            let at = PackageDir::path_of(&self.root, path.as_str());
            if let Some(dir) = at.parent()
                && !self.dirs.contains(dir)
            {
                OutputFile::create_dirs(dir).map_err(WriteError::Directory)?;
                self.dirs.insert(dir.to_owned());
            }
            OutputFile::write_new(&at, bytes).map_err(WriteError::File)?;
            self.hashes.insert(sha256);
        }
        self.rows
            .insert(path.clone(), hashed)
            .map_err(WriteError::Package)?;
        if Self::keeps(&path) {
            self.kept.entry(sha256).or_insert_with(|| bytes.to_vec());
        }
        self.written.insert(path, sha256);
        Ok(())
    }

    /// Writes the package's index; the package as written.
    pub fn finish(self) -> Result<WrittenPackage, WriteError> {
        let encoded = self.rows.finish().map_err(WriteError::Package)?;
        DurableFile::write(&self.root.join(FileIndex::PATH), &encoded.bytes)
            .map_err(WriteError::Index)?;
        Ok(WrittenPackage {
            fingerprint: encoded.index.fingerprint(),
            source: KeptSource::new(encoded.bytes, self.written, self.kept),
        })
    }

    /// Whether it keeps the bytes of the file at `path`: one a load reads, as
    /// `PackageFiles::reads` says, or one of a map, which a load on that map reads.
    fn keeps(path: &PackagePath) -> bool {
        PackageFiles::reads(path) || path.is_under(PackageFiles::MAPS)
    }
}

#[cfg(test)]
mod tests;
