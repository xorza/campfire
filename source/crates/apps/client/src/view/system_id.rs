use std::collections::BTreeMap;

use campfire_client_files::EffectsFile;
use campfire_common::DeclaredName;

/// A particle system's place among the systems of the mode's effects file, as the effects' book
/// and the looks that name a system both hold it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct SystemId(u32);

impl SystemId {
    /// The id of each system of `file`, by its name: its place among the file's systems, so the
    /// book and a look resolve a system's name alike, each as it loads.
    pub(crate) fn of_file(file: &EffectsFile) -> BTreeMap<DeclaredName, Self> {
        let names = file.systems().keys().enumerate();
        let id = |at| Self(u32::try_from(at).expect("a file's systems fit u32"));
        names.map(|(at, name)| (name.clone(), id(at))).collect()
    }

    pub(crate) fn index(self) -> usize {
        usize::try_from(self.0).expect("a u32 fits usize")
    }
}

#[cfg(test)]
pub(crate) mod reach_in {
    use crate::view::system_id::SystemId;

    impl SystemId {
        /// The id of the system at `at` among its file's.
        pub(crate) fn nth(at: usize) -> Self {
            Self(u32::try_from(at).unwrap())
        }
    }
}
