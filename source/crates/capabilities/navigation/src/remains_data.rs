use campfire_common::DeclaredName;
use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, Section, SectionTable};
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use campfire_units::{BodyForm, MoveStep, Remains, Surface};
use campfire_values::UnitType;
use serde::{Deserialize, Serialize};

use crate::error::NavigationDataError;

/// A unit type's `remains`: the surface of the mode's `[navigation]` its static body is of once
/// its unit is dead, as `"rubble"` (04-capabilities/navigation.md, A dead body leaves ground of
/// its remains). The body of a type of none goes as its unit dies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RemainsData(pub DeclaredName);

impl DataSection for RemainsData {
    const TABLE: DataTable = DataTable::new("A unit type's `remains`");
}

impl Section for RemainsData {
    const TABLE: SectionTable = SectionTable::UnitType;
    const KEY: &'static str = "remains";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}

impl RemainsData {
    /// The surface of each unit type of `remains`; an error for a surface the mode does not
    /// declare, or for a type of no body or one that walks, as only a static body remains.
    pub(crate) fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Remains>, BookError> {
        let bodies = cx.book::<ById<UnitType, BodyForm>>()?;
        let steps = cx.book::<ById<UnitType, MoveStep>>()?;
        let names = cx.names_if::<Surface>()?;
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            let Some(Self(name)) = unit.data.section::<Self>() else {
                continue;
            };
            let bodied = bodies.get(unit.unit_type).is_some();
            if !bodied || steps.get(unit.unit_type).is_some() {
                return Err(unit.at().rule(NavigationDataError::RemainsNotStatic));
            }
            let surface = names.and_then(|names| names.named(name.as_str()));
            let unknown = || NavigationDataError::UnknownSurface(name.clone());
            let surface = surface.ok_or_else(|| unit.at().rule(unknown()))?;
            book.set(unit.unit_type, Remains(surface));
        }
        Ok(book.build())
    }
}
