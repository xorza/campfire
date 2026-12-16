use campfire_actions::{ActionKeys, Targeting};
use campfire_codec::{TomlTable, TomlValue};
use campfire_combat::DeathActionData;
use campfire_common::DeclaredName;
use campfire_values::TagFilterData;
use serde::Serialize;

use crate::zero_hour::format::ini::death_type::{DeathType, DeathTypes};
use crate::zero_hour::format::ini::object_ini::ini_hole_expose::IniHoleExpose;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::loss::hole_drop_cause::HoleDropCause;
use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::types::import_names::ProjectileNames;

/// The hole a building leaves as it dies: its hole's type, and the deaths it leaves it on
/// (09-zero-hour.md, A hole is its building's death).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HoleDeath {
    pub(crate) hole: DeclaredName,
    pub(crate) deaths: DeathTypes,
}

/// The hole's effect as data writes it, `{ spawn = { unit_type, turned = true }, to = "source" }`.
#[derive(Debug, Serialize)]
struct Leaves<'a> {
    spawn: LeftHole<'a>,
    to: &'static str,
}

#[derive(Debug, Serialize)]
struct LeftHole<'a> {
    unit_type: &'a DeclaredName,
    turned: bool,
}

impl HoleDeath {
    /// The hole of `expose`, the `RebuildHoleExposeDie` of `building`, whose hole the import
    /// made: `Narrowed` for a module whose levels or statuses narrow its deaths, and `NoHole` for
    /// a hole of no unit type of `names`, as its `HoleName` names no object of `rules` or its
    /// object gives none.
    pub(crate) fn of(
        building: &IniObject,
        expose: &IniHoleExpose,
        rules: &ZeroHourRules,
        names: &ProjectileNames<'_>,
    ) -> Result<Self, HoleDropCause> {
        if expose.narrowed {
            return Err(HoleDropCause::Narrowed);
        }
        let hole = rules.objects.named(&IniHoleExpose::hole_of(&building.name));
        let hole = hole
            .and_then(|hole| TypeName::of(hole).ok())
            .filter(|hole| names.has(hole))
            .ok_or(HoleDropCause::NoHole)?;
        Ok(Self {
            hole: hole.declared().clone(),
            deaths: expose.deaths,
        })
    }

    /// The table of its death action: of no target, of its deaths' kinds, none for every death,
    /// under `built`, the test of a unit that is no site, as a site leaves no hole, which spawns
    /// its hole at its unit's place and facing (04-capabilities/actions.md, A spawn may face as its
    /// maker).
    pub(crate) fn table(&self, built: &TagFilterData) -> TomlTable {
        let keys = ActionKeys {
            when: Some(built.clone()),
            ..ActionKeys::new(Targeting::None)
        };
        let deaths = if self.deaths == DeathTypes::ALL {
            Vec::new()
        } else {
            self.deaths.iter().map(DeathType::kind).collect()
        };
        let mut table = keys.table(&DeathActionData { deaths });
        let leaves = Leaves {
            spawn: LeftHole {
                unit_type: &self.hole,
                turned: true,
            },
            to: "source",
        };
        table.insert("on_resolve".to_owned(), TomlValue::of(&[leaves]));
        table
    }
}
