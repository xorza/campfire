use std::collections::BTreeMap;
use std::iter;
use std::str;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use campfire_codec::{Binary, Toml};
use campfire_common::PackageFingerprint;
use campfire_values::PackagePath;
use campfire_vitals::SharedCounter;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::content_hash::ContentHash;
use crate::error::ContentError;
use crate::file_index::{FileIndex, PlacedRow};
use crate::package_source::PackageSource;

/// A package's files as its client reads them, on demand: its index, and the source it reads
/// each file from, checked against the file's row, so a file read is the one the fingerprint
/// names.
#[derive(Debug)]
pub struct PackageReader {
    /// Shared with a store that found the package by it.
    index: Arc<FileIndex>,
    source: Box<dyn PackageSource>,
    /// Each row whose bytes the source holds at another path, by its path: the first path of its
    /// SHA-256 that the source holds.
    elsewhere: BTreeMap<PackagePath, PackagePath>,
    /// Whether each row was read, by its place, so a read of one read before counts, as what was
    /// read once is to stay in memory (02-engine-core.md, A package reader counts its reads, and a
    /// read again).
    read: Box<[AtomicBool]>,
    files: SharedCounter,
    bytes: SharedCounter,
    again: SharedCounter,
}

/// The reads of a package's files since its open: the files and their bytes, and the reads of a
/// file read before.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageReads {
    pub files: u64,
    pub bytes: u64,
    pub again: u64,
}

impl PackageReader {
    /// The reader of the package `source` holds, by its `index`: each row reads from the first
    /// path of its SHA-256, in the index's order, that the source holds by its exact name, so a
    /// package holds each SHA-256 once (05-protocol-spec.md, A package holds each SHA-256 once).
    /// `Missing` for the first row whose SHA-256 the source holds at no path, and for an index
    /// the source does not hold by its exact name. The source is asked once, of the index's name
    /// and then each row's, so it lists each directory on their way once an open.
    pub(crate) fn open(
        index: Arc<FileIndex>,
        source: Box<dyn PackageSource>,
    ) -> Result<Self, ContentError> {
        let index_path = FileIndex::path();
        let held = source.holds(&mut iter::once(&index_path).chain(index.paths()))?;
        // In every build: a `zip` would take a short answer's missing tail as held nowhere, or
        // drop a long one's.
        assert_eq!(
            held.len(),
            1 + index.paths().count(),
            "a source answers each path"
        );
        let mut held = held.into_iter();
        if held.next() != Some(true) {
            return Err(ContentError::Missing { path: index_path });
        }
        let mut elsewhere = BTreeMap::new();
        {
            let mut firsts: BTreeMap<ContentHash, &PackagePath> = BTreeMap::new();
            for ((path, row), held) in index.rows().zip(held) {
                if held {
                    firsts.entry(row.sha256).or_insert(path);
                }
            }
            for (path, row) in index.rows() {
                let first = firsts
                    .get(&row.sha256)
                    .ok_or_else(|| ContentError::Missing { path: path.clone() })?;
                if *first != path {
                    elsewhere.insert(path.clone(), (*first).clone());
                }
            }
        }
        let read = (0..index.len()).map(|_| AtomicBool::new(false)).collect();
        Ok(Self {
            index,
            source,
            elsewhere,
            read,
            files: SharedCounter::new(),
            bytes: SharedCounter::new(),
            again: SharedCounter::new(),
        })
    }

    /// Its reads since its open.
    pub fn reads(&self) -> PackageReads {
        PackageReads {
            files: self.files.total(),
            bytes: self.bytes.total(),
            again: self.again.total(),
        }
    }

    pub fn fingerprint(&self) -> PackageFingerprint {
        self.index.fingerprint()
    }

    pub fn index(&self) -> &FileIndex {
        &self.index
    }

    /// Every file under the directory `dir`, in the order of their paths, as its index lists them.
    pub fn files_under<'a>(&'a self, dir: &'a str) -> impl Iterator<Item = &'a PackagePath> {
        self.index
            .rows()
            .map(|(path, _)| path)
            .filter(move |path| path.is_under(dir))
    }

    /// The bytes of any file of the package, as an asset is read when it is drawn: read now, and
    /// checked against its row. A path the index does not list is missing.
    pub fn read_file(&self, path: &PackagePath) -> Result<Vec<u8>, ContentError> {
        let placed = self
            .index
            .placed(path)
            .ok_or_else(|| ContentError::Missing { path: path.clone() })?;
        self.read_row(path, placed)
    }

    /// The TOML data file at `path`, which a load does not keep, read now, checked against its
    /// row, and read as a `T`, as a session's map is.
    pub fn read_data<T: DeserializeOwned>(&self, path: &PackagePath) -> Result<T, ContentError> {
        decode_toml(path, &self.read_file(path)?)
    }

    /// The binary data file at `path`, which a load does not keep, read now, checked against its
    /// row, and decoded as a `T`, as a map's height grid is.
    pub fn read_binary<T: Serialize + DeserializeOwned>(
        &self,
        path: &PackagePath,
    ) -> Result<T, ContentError> {
        let bytes = self.read_file(path)?;
        Binary::decode(&bytes).map_err(|error| ContentError::Binary {
            path: path.clone(),
            error,
        })
    }

    /// The bytes of the file at `path`, whose row is `placed`, read from where the source holds
    /// them no further than its row's size, and refused, by the path read, when they differ from
    /// it; counted as read once the source gave them.
    fn read_row(&self, path: &PackagePath, placed: PlacedRow) -> Result<Vec<u8>, ContentError> {
        let PlacedRow { row, place } = placed;
        let at = self.elsewhere.get(path).unwrap_or(path);
        let bytes = self.source.read(at, row.size)?;
        let size = u64::try_from(bytes.len()).expect("a file length fits u64");
        self.files.add(1);
        self.bytes.add(size);
        let place = usize::try_from(place).expect("a place fits usize");
        if self.read[place].swap(true, Ordering::Relaxed) {
            self.again.add(1);
        }
        if size != row.size || ContentHash::of(&bytes) != row.sha256 {
            return Err(ContentError::Changed { path: at.clone() });
        }
        Ok(bytes)
    }
}

/// The text of the file at `path`, whose bytes are `bytes`; refused when they are not UTF-8.
pub(crate) fn decode_text<'a>(
    path: &PackagePath,
    bytes: &'a [u8],
) -> Result<&'a str, ContentError> {
    str::from_utf8(bytes).map_err(|error| ContentError::NotText {
        path: path.clone(),
        error,
    })
}

/// The TOML data file at `path`, whose bytes are `bytes`, read as a `T`.
pub(crate) fn decode_toml<T: DeserializeOwned>(
    path: &PackagePath,
    bytes: &[u8],
) -> Result<T, ContentError> {
    Toml::parse(decode_text(path, bytes)?).map_err(|error| ContentError::Data {
        path: path.clone(),
        error,
    })
}
