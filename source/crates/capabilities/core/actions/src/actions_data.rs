use std::collections::BTreeMap;

use campfire_codec::{TomlError, TomlTable, TomlValue};
use campfire_common::DeclaredName;
use campfire_declarations::{BookCx, ReadValue, Section, SectionReaders, SectionTable};
use campfire_script::{ApiVersion, Status};
use campfire_values::PackageIndex;

use crate::action_data::ActionData;
use crate::action_kind::ActionKind;

/// A package's `[actions]`: its actions, by id.
#[derive(Debug, Default)]
pub struct ActionsData(pub BTreeMap<DeclaredName, ActionData>);

impl ActionsData {
    /// The kind of the action `id` of the package at `package`; none for a name the package does
    /// not have, which is the books' problem.
    pub fn kind_of(
        cx: &BookCx<'_>,
        package: PackageIndex,
        id: &DeclaredName,
    ) -> Option<ActionKind> {
        let actions = cx.package(package).content.get::<Self>()?;
        actions.0.get(id).map(ActionData::kind)
    }
}

impl Section for ActionsData {
    const TABLE: SectionTable = SectionTable::Package;
    const KEY: &'static str = "actions";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}

/// Each action read with the release's readers, which read its lists' effects.
impl ReadValue for ActionsData {
    fn read_value(value: TomlValue, readers: &SectionReaders) -> Result<Self, TomlError> {
        let tables = value.read::<BTreeMap<DeclaredName, TomlTable>>()?;
        let actions = tables
            .into_iter()
            .map(|(id, table)| Ok((id, ActionData::read(table, readers)?)));
        Ok(Self(actions.collect::<Result<_, TomlError>>()?))
    }

    /// None: its keys are the ids of the actions.
    fn fields() -> &'static [&'static str] {
        &[]
    }
}
