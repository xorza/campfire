use std::collections::{BTreeMap, BTreeSet};

use campfire_values::PackagePath;

use crate::zero_hour::archive_path::ArchivePath;

/// Each model and animation the looks converted, by its path in the package, held until the
/// write, which takes each one a look names and drops the rest: the one owner of the encoded
/// files (09-zero-hour.md, The stages give a type's sections to one store). Its bound is the
/// install's: a file for each render object and each animation an object names.
#[derive(Debug)]
pub(crate) struct ConvertedModels {
    files: BTreeMap<PackagePath, ConvertedFile>,
}

/// A file converted and not yet written: a model, or an animation's bytes.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ConvertedFile {
    Model(ConvertedModel),
    Animation(Vec<u8>),
}

/// A model converted and not yet written: its file's bytes, the textures it draws with, and
/// the names of those no archive holds.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ConvertedModel {
    pub(crate) glb: Vec<u8>,
    pub(crate) textures: BTreeSet<ArchivePath>,
    pub(crate) missing_textures: BTreeSet<String>,
}

impl ConvertedModels {
    pub(crate) const fn new() -> Self {
        Self {
            files: BTreeMap::new(),
        }
    }

    /// Holds `file` at `path`, in place of one held there before.
    pub(crate) fn hold(&mut self, path: PackagePath, file: ConvertedFile) {
        self.files.insert(path, file);
    }

    /// The file at `path`, which it holds no more; none for a path it never held, or gave
    /// already.
    pub(crate) fn take(&mut self, path: &PackagePath) -> Option<ConvertedFile> {
        self.files.remove(path)
    }
}

#[cfg(test)]
mod tests {
    use campfire_values::PackagePath;

    use crate::zero_hour::looks::converted_models::{ConvertedFile, ConvertedModels};

    #[test]
    fn a_held_file_is_taken_once() {
        let path = |text: &str| PackagePath::parse(text).unwrap();
        let mut converted = ConvertedModels::new();
        let [walk, run] = ["client/animations/walk.glb", "client/animations/run.glb"].map(path);
        converted.hold(walk.clone(), ConvertedFile::Animation(vec![1, 2]));
        converted.hold(run.clone(), ConvertedFile::Animation(vec![3]));
        assert_eq!(
            converted.take(&walk),
            Some(ConvertedFile::Animation(vec![1, 2]))
        );
        assert_eq!(converted.take(&walk), None);
        assert_eq!(converted.take(&path("client/models/tank.glb")), None);
        assert_eq!(
            converted.take(&run),
            Some(ConvertedFile::Animation(vec![3]))
        );
    }
}
