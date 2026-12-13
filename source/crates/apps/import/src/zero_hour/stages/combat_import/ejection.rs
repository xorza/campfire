use campfire_actions::{ActionKeys, Targeting};
use campfire_codec::{TomlTable, TomlValue};
use campfire_combat::DeathActionData;
use campfire_common::DeclaredName;
use campfire_values::TagFilterData;
use serde::Serialize;

use crate::zero_hour::error::{NameError, ZeroHourError};
use crate::zero_hour::format::ini::creation_list_ini::CreationNugget;
use crate::zero_hour::format::ini::death_type::{DeathType, DeathTypes};
use crate::zero_hour::format::ini::object_ini::ini_eject_pilot::IniEjectPilot;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::loss::eject_drop_cause::EjectDropCause;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::types::import_names::{PlannedType, ProductionNames};

/// A pilot its type ejects as it dies: the pilot's type, the deaths it ejects on, and the test of
/// its unit's tags it ejects under, a level's tag and none of `hijacked`, as an `EjectPilotDie`
/// tests its `VeterancyLevels` and its `ExemptStatus` (09-zero-hour.md, An ejection is a
/// death action).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Ejection {
    pub(crate) pilot: DeclaredName,
    pub(crate) deaths: DeathTypes,
    pub(crate) when: Option<TagFilterData>,
}

/// The ejection's effect as data writes it, `{ spawn = { unit_type, inherits }, to = "source" }`.
#[derive(Debug, Serialize)]
struct Eject<'a> {
    spawn: EjectSpawn<'a>,
    to: &'static str,
}

#[derive(Debug, Serialize)]
struct EjectSpawn<'a> {
    unit_type: &'a DeclaredName,
    inherits: &'a DeclaredName,
}

impl Ejection {
    /// Plans the unit type of each pilot an `EjectPilotDie` of `rules` ejects, as the weapons'
    /// ends plan theirs, so an ejection names a type whoever ejects it. An error for a type's name
    /// another object took.
    pub(crate) fn plan<'r>(
        rules: &'r ZeroHourRules,
        names: &mut ProductionNames<'r>,
    ) -> Result<(), ZeroHourError> {
        let modules = rules.objects.objects().flat_map(IniObject::eject_pilots);
        for pilot in modules.filter_map(|module| Self::pilot(module, rules).ok()) {
            names.admit(pilot).map_err(NameError::from)?;
        }
        Ok(())
    }

    /// The type of the pilot `module` ejects on the ground: the one object its ground list makes
    /// where it runs, of a unit type that gains levels. `List` for a list of no file or of other
    /// nuggets, `NoPilot` for an object of no such type.
    pub(super) fn pilot<'r>(
        module: &IniEjectPilot,
        rules: &'r ZeroHourRules,
    ) -> Result<PlannedType<'r>, EjectDropCause> {
        let list = module.ground.as_deref().ok_or(EjectDropCause::List)?;
        let nuggets = rules.creation_lists.lists().get(list);
        let [CreationNugget::Objects(creation)] = nuggets.map_or(&[][..], Vec::as_slice) else {
            return Err(EjectDropCause::List);
        };
        let [name] = creation.names.as_slice() else {
            return Err(EjectDropCause::List);
        };
        if creation.count != 1 || creation.inside {
            return Err(EjectDropCause::List);
        }
        let object = rules.objects.named(name).ok_or(EjectDropCause::NoPilot)?;
        if !object.experience().trainable {
            return Err(EjectDropCause::NoPilot);
        }
        PlannedType::of(object, rules).map_err(|_| EjectDropCause::NoPilot)
    }

    /// The table of its death action: of no target, of its deaths' kinds, none for every death,
    /// of its test, which spawns its pilot where its unit died at the unit's level on `track`
    /// (04-capabilities/actions.md, A spawn may take its maker's level).
    pub(crate) fn table(&self, track: &DeclaredName) -> TomlTable {
        let keys = ActionKeys {
            when: self.when.clone(),
            ..ActionKeys::new(Targeting::None)
        };
        let deaths = if self.deaths == DeathTypes::ALL {
            Vec::new()
        } else {
            self.deaths.iter().map(DeathType::kind).collect()
        };
        let mut table = keys.table(&DeathActionData { deaths });
        let eject = Eject {
            spawn: EjectSpawn {
                unit_type: &self.pilot,
                inherits: track,
            },
            to: "source",
        };
        table.insert("on_resolve".to_owned(), TomlValue::of(&[eject]));
        table
    }
}
