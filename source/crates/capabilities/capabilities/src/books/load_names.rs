use std::collections::BTreeSet;

use campfire_common::DeclaredName;
use campfire_declarations::{BookCx, BookError, NameChecks, NamedScripts, NamedTexts, StateFields};
use campfire_mode::{MapData, ModeData};
use campfire_names::{KindNames, NameHeld};
use campfire_units::TypeParamsData;
use campfire_values::NameKind;

/// The names of a match's packages that scripts and data name, each kind of id as the names its
/// module declares, and the names of no id of their own as the modules' sections give them: what
/// the load resolves a script's names by; and what the modules' data names of the scripts, the
/// texts and the state, which the load checks across the packages (02-engine-core.md, A module
/// checks the rules of its own data). A kind of no module the match runs has none.
#[derive(Debug)]
pub struct LoadNames {
    tables: KindNames,
    checks: NameChecks,
    scripts: NamedScripts,
    texts: NamedTexts,
    state_fields: StateFields,
    /// The params a handle holds: each unit type's, each map marker's, and each the mode declares
    /// its maps' markers may hold.
    handle_params: BTreeSet<DeclaredName>,
}

impl LoadNames {
    /// The names of the build `cx`, each built by its owner as the build asks for it; an error
    /// for the first a builder refuses.
    pub(crate) fn of(cx: &mut BookCx<'_>) -> Result<Self, BookError> {
        let tables = cx.kind_names()?;
        let map = cx
            .given::<MapData>()
            .expect("the load gives the mode's map");
        let type_params = cx
            .types()
            .iter()
            .filter_map(|unit| unit.data.section::<TypeParamsData>());
        let type_params = type_params.flat_map(|params| params.0.keys());
        let marker_params = map.markers.iter().flat_map(|marker| marker.params.keys());
        let declared = cx.given::<ModeData>().into_iter();
        let declared = declared.flat_map(|data| &data.marker_params);
        let handle_params = type_params
            .chain(marker_params)
            .chain(declared)
            .cloned()
            .collect();
        Ok(Self {
            tables,
            checks: cx.take_fact::<NameChecks>()?.unwrap_or_default(),
            scripts: cx.take_fact::<NamedScripts>()?.unwrap_or_default(),
            texts: cx.take_fact::<NamedTexts>()?.unwrap_or_default(),
            state_fields: cx.take_fact::<StateFields>()?.unwrap_or_default(),
            handle_params,
        })
    }

    /// The scripts the packages' data names, each with a role it serves.
    pub const fn scripts(&self) -> &NamedScripts {
        &self.scripts
    }

    /// The texts the packages' data names.
    pub const fn texts(&self) -> &NamedTexts {
        &self.texts
    }

    /// Whether a unit type or a map marker holds the param `name`, as a script may read it after
    /// a handle's `.params`.
    pub fn has_handle_param(&self, name: &str) -> bool {
        self.handle_params.contains(name)
    }

    /// The state fields the packages' data declares, of a modifier or a unit type.
    pub const fn state_fields(&self) -> &StateFields {
        &self.state_fields
    }

    /// Whether the match has the name `name` of `kind`, a unit type of the mode's scope; none for
    /// a kind whose names are a package's own, as its modifiers and abilities, which the load
    /// reads of the package itself, and for one read by its text, as a filter. A kind of no
    /// module the match runs has no name.
    pub fn has(&self, kind: NameKind, name: &str) -> Option<bool> {
        match self.tables.has(kind, name) {
            NameHeld::Held => Some(true),
            NameHeld::Missing => Some(false),
            NameHeld::PackageOwn => None,
            NameHeld::NoTable if kind.is_scoped() => None,
            NameHeld::NoTable => self.checks.has(&self.tables, kind, name),
        }
    }
}

#[cfg(test)]
mod tests {
    use campfire_names::NameHeld;
    use campfire_values::NameKind;

    use crate::books::load_names::LoadNames;

    impl LoadNames {
        /// Whether the load knows how to check a name of `kind`: by a table, a module's check, or
        /// the package that holds it.
        pub(crate) fn knows(&self, kind: NameKind) -> bool {
            self.tables.has(kind, "") != NameHeld::NoTable
                || kind.is_scoped()
                || self.checks.checks(kind)
        }
    }
}
