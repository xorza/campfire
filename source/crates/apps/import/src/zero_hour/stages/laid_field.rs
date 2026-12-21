use campfire_actions::{ActionKeys, ListHook};
use campfire_codec::{TomlTable, TomlValue};
use campfire_combat::DeathActionData;
use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_units::Tether;
use campfire_values::FilterData;
use serde::Serialize;

use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::object_ini::ini_minefield_maker::IniMinefieldMaker;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;

/// A `GenerateMinefieldBehavior`'s field as a spawn lays it, `spawn = { unit_type, border, clear,
/// tethered }`: its mine in rings a mine's width apart out to its distance, the shipped
/// `StandardMinefieldDistance` for none, about its unit's body, or about a mine at its center
/// unless `SmartBorderSkipInterior`, and none where a structure stands within its share of a mine's
/// radius, `SkipIfThisMuchUnderStructure`, as `placeMinesAroundCircle` and `placeMineAt` lay them
/// (04-capabilities/actions.md, A minefield is a border of spawns; 04-capabilities/actions.md, A
/// minefield may ring a point); tethered as the field's holder says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct LaidField {
    unit_type: DeclaredName,
    border: LaidBorder,
    clear: LaidClear,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) tethered: Option<Tether>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct LaidBorder {
    spacing: Num,
    reach: Num,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    centered: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct LaidClear {
    radius: Num,
    of: FilterData,
}

/// A death action's spawn of a field where its unit died, `{ spawn, to = "source" }`.
#[derive(Debug, Serialize)]
struct DiedSpawn<'a> {
    spawn: &'a LaidField,
    to: &'static str,
}

impl LaidField {
    /// The field `field` of `rules` lays of `mine`, of the type `unit_type`, tethered to nothing;
    /// none for a mine of no width, or a number the engine does not hold.
    pub(crate) fn of(
        rules: &ZeroHourRules,
        field: &IniMinefieldMaker,
        (mine, unit_type): (&IniObject, DeclaredName),
    ) -> Option<Self> {
        let radius = mine.geometry().bounding_circle();
        let num = |value: f32| {
            game_float::to_num(value)
                .ok()
                .filter(|&value| value >= Num::ZERO)
        };
        let spacing = num(radius * 2.0).filter(|&spacing| spacing > Num::ZERO)?;
        let reach = num(field.distance.unwrap_or(rules.game_data.minefield_distance))?;
        let clear = num(radius * field.under_structure)?;
        Some(Self {
            unit_type,
            border: LaidBorder {
                spacing,
                reach,
                centered: !field.skips_interior,
            },
            clear: LaidClear {
                radius: clear,
                of: rules.names.structures.clone(),
            },
            tethered: None,
        })
    }

    /// Its table under `[actions]`, of `keys`: a death action that lays it where its unit died, as
    /// a field `GenerateOnlyOnDeath` lays it.
    pub(crate) fn death_table(&self, keys: &ActionKeys) -> TomlTable {
        let mut table = keys.table(&DeathActionData::default());
        let spawn = DiedSpawn {
            spawn: self,
            to: "source",
        };
        ListHook::OnResolve.insert(&mut table, TomlValue::of(&[spawn]));
        table
    }
}
