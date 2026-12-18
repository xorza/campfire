use campfire_common::DeclaredName;
use campfire_script::ScriptRole;
use campfire_values::{PackageIndex, PackagePath};

use crate::fact::Fact;

/// The scripts the packages' data names, each with a role it serves and the params it may read
/// there: a fact the modules whose data names a script add to, which the load's checks of the
/// scripts read (02-engine-core.md, A module checks the rules of its own data).
#[derive(Debug, Default)]
pub struct NamedScripts(Vec<NamedScript>);

/// A script of the package at `package` that data of the package at `by` names, to serve `role`:
/// the names of a package's scope it gives are `by`'s (06-script-api.md, A script means the names
/// of the package that names it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedScript {
    pub package: PackageIndex,
    pub path: PackagePath,
    pub by: PackageIndex,
    pub role: ScriptRole,
    pub params: ScriptParams,
}

/// The params a script may read in a role.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScriptParams {
    /// Those its data gives it, as an action's.
    Named(Vec<DeclaredName>),
    /// The mode's, as an AI reads them.
    Mode,
}

impl Fact for NamedScripts {}

impl NamedScripts {
    /// Adds `script`, which data names.
    pub fn name(&mut self, script: NamedScript) {
        self.0.push(script);
    }

    /// Each script data names, in the order the modules named them.
    pub fn iter(&self) -> std::slice::Iter<'_, NamedScript> {
        self.0.iter()
    }
}

impl<'a> IntoIterator for &'a NamedScripts {
    type Item = &'a NamedScript;
    type IntoIter = std::slice::Iter<'a, NamedScript>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
