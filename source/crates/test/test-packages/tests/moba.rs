//! The MOBA packages, read from disk, and in memory with edits made and their indexes written
//! again.

use std::path::PathBuf;

use campfire_common::MapName;
use campfire_package::{LoadError, ModePackages};
use campfire_package_disk::PackageDir;
use campfire_package_disk::internals::TreeDir;
use campfire_test_packages::{Edit, PackageTree, TestMode};

/// The map of the MOBA's 3v3.
pub(crate) fn two_lanes() -> MapName {
    TestMode::Moba3v3.map()
}

/// The MOBA's 3v3 in `dir` on its map.
pub(crate) fn load(dir: &TreeDir) -> Result<ModePackages, LoadError> {
    ModePackages::at(dir, Some(&two_lanes()))
}

pub(crate) fn moba() -> PathBuf {
    PackageDir::workspace("test/moba")
}

/// The MOBA packages, read from disk: a test reads them once, and edits copies of them.
pub(crate) fn tree() -> PackageTree {
    PackageTree::of(TestMode::Moba3v3)
}

/// A copy of the MOBA packages `base` with `edits` made, each to a file by its path from their
/// root: their 3v3.
pub(crate) fn edited<'a>(
    base: &PackageTree,
    edits: impl IntoIterator<Item = (&'a str, Edit<'a>)>,
) -> TreeDir {
    edited_at(base, TestMode::Moba3v3.root(), edits)
}

/// A copy of the MOBA packages `base` with `edits` made, each to a file by its path from their
/// root: the package at `root`.
pub(crate) fn edited_at<'a>(
    base: &PackageTree,
    root: &str,
    edits: impl IntoIterator<Item = (&'a str, Edit<'a>)>,
) -> TreeDir {
    let mut tree = base.clone();
    tree.edit_all(edits);
    tree.into_dir(root)
}
