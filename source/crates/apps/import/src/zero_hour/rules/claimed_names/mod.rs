use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use campfire_common::DeclaredName;

use crate::zero_hour::error::{NameClash, NameError, NameSpace};
use crate::zero_hour::rules::import_name::ImportName;

/// One namespace of the install, as the stage that makes its names holds it: the original that
/// took each name a package gives, so a name is converted and checked in one call
/// (09-zero-hour.md, A name is claimed once).
#[derive(Debug)]
pub(crate) struct ClaimedNames {
    space: NameSpace,
    taken: BTreeMap<DeclaredName, String>,
}

impl ClaimedNames {
    pub(crate) const fn new(space: NameSpace) -> Self {
        Self {
            space,
            taken: BTreeMap::new(),
        }
    }

    /// The name a package gives `original`, an INI's text, which it takes for it; the same one
    /// for an original that took it before. An error for a name past the bytes a declared name
    /// holds, and for one another original of its namespace took.
    pub(crate) fn claim(&mut self, original: &str) -> Result<DeclaredName, NameError> {
        let name = ImportName::latin(original).declared()?;
        match self.taken.entry(name) {
            Entry::Vacant(free) => {
                let name = free.key().clone();
                free.insert(original.to_owned());
                Ok(name)
            }
            Entry::Occupied(taken) if taken.get() == original => Ok(taken.key().clone()),
            Entry::Occupied(taken) => Err(NameError::Clash(NameClash {
                space: self.space,
                first: taken.get().clone(),
                second: original.to_owned(),
            })),
        }
    }
}

#[cfg(test)]
mod tests;
