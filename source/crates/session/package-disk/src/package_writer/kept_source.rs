use std::collections::BTreeMap;
use std::sync::Arc;

use campfire_package_format::{ContentError, ContentHash, FileIndex, PackageSource};
use campfire_values::PackagePath;

/// The files of a written package that a load reads, as its writer wrote them, so a load of what
/// was just written reads no file back: its index, each row's SHA-256, and the bytes of each
/// SHA-256 a kept row has, whichever row a reader takes them from. It holds every row by its
/// name, and reads `Missing` for one whose bytes it did not keep. Each holder shares the one
/// copy, as a reader keeps its source.
#[derive(Debug, Clone)]
pub struct KeptSource(Arc<Kept>);

#[derive(Debug)]
struct Kept {
    index: Vec<u8>,
    rows: BTreeMap<PackagePath, ContentHash>,
    files: BTreeMap<ContentHash, Vec<u8>>,
}

impl KeptSource {
    pub(super) fn new(
        index: Vec<u8>,
        rows: BTreeMap<PackagePath, ContentHash>,
        files: BTreeMap<ContentHash, Vec<u8>>,
    ) -> Self {
        Self(Arc::new(Kept { index, rows, files }))
    }
}

impl PackageSource for KeptSource {
    fn read_index(&self) -> Result<Vec<u8>, ContentError> {
        Ok(self.0.index.clone())
    }

    fn holds(
        &self,
        paths: &mut dyn Iterator<Item = &PackagePath>,
    ) -> Result<Vec<bool>, ContentError> {
        let index = FileIndex::path();
        let held = |path: &PackagePath| *path == index || self.0.rows.contains_key(path);
        Ok(paths.map(held).collect())
    }

    fn read(&self, path: &PackagePath, size: u64) -> Result<Vec<u8>, ContentError> {
        let kept = self.0.rows.get(path).and_then(|row| self.0.files.get(row));
        let bytes = kept.ok_or_else(|| ContentError::Missing { path: path.clone() })?;
        if u64::try_from(bytes.len()) != Ok(size) {
            return Err(ContentError::Changed { path: path.clone() });
        }
        Ok(bytes.clone())
    }
}
