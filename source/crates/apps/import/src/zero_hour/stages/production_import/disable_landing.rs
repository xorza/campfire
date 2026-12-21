use campfire_actions::{ActionKeys, ListHook};
use campfire_codec::{TomlTable, TomlValue};
use campfire_combat::DeathActionData;
use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_values::{AnyOf, FilterData, FilterTag, RelationSet, TagFilterData};
use serde::Serialize;

use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::object_ini::ini_emp::IniEmp;
use crate::zero_hour::format::ini::object_ini::ini_leaflet_drop::IniLeafletDrop;
use crate::zero_hour::loss::power_drop_cause::PowerDropCause;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::types::area_write::AreaWrite;

/// A death action that lands an area of the type `area` where its unit died, which disables each
/// unit it hits by the modifier `emp` of the tag `disabled` for `disabled_ms`, as a leaflet drop
/// and an EMP disable by `DISABLED_EMP`; of an EMP, it first kills each aircraft in the air of no
/// `emp_hardened`, and spares each other aircraft in the air, as `EMPUpdate::doDisableAttack`
/// does (09-zero-hour.md, A leaflet's and a pulse's ends disable).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DisableLanding {
    pub(crate) area: DeclaredName,
    modifier: DeclaredName,
    disabled_ms: u64,
    flying: Option<FlyingCases>,
}

/// An EMP's cases of the aircraft in the air: those it kills, and those it spares.
#[derive(Debug, Clone, PartialEq, Eq)]
struct FlyingCases {
    killed: TagFilterData,
    spared: TagFilterData,
}

/// What a disabling area is: its landing, and its area type's section.
#[derive(Debug)]
pub(crate) struct DisableArea {
    pub(crate) landing: DisableLanding,
    pub(crate) write: AreaWrite,
}

/// A death action's landing where its unit died, `{ land = { area, on_hit }, to = "source" }`.
#[derive(Debug, Serialize)]
struct DiedLanding<'a> {
    land: Land<'a>,
    to: &'static str,
}

#[derive(Debug, Serialize)]
struct Land<'a> {
    area: &'a DeclaredName,
    on_hit: TomlValue,
}

/// A listed modifier, `{ modifier = { id, duration_ms } }`.
#[derive(Debug, Serialize)]
struct Applied<'a> {
    modifier: AppliedTable<'a>,
}

#[derive(Debug, Serialize)]
struct AppliedTable<'a> {
    id: &'a DeclaredName,
    duration_ms: u64,
}

/// A listed `first`, `{ first = [ … ] }`.
#[derive(Debug, Serialize)]
struct First<'a> {
    first: [Case<'a>; 3],
}

/// A case of a `first`: its list while its unit's tags pass `when`, or always for none.
#[derive(Debug, Serialize)]
struct Case<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    when: Option<&'a TagFilterData>,
    then: TomlValue,
}

/// A listed kill, `{ kill = {} }`.
#[derive(Debug, Serialize)]
struct Kill {
    kill: Fields,
}

/// A table of no field.
#[derive(Debug, Serialize)]
#[expect(
    clippy::empty_structs_with_brackets,
    reason = "serde writes a struct of braces as a table, and a unit struct as no value"
)]
struct Fields {}

impl DisableArea {
    /// The area of the leaflets of `leaflets`, its type `area`: it reaches its source's enemies,
    /// infantry or vehicles, within its `AffectRadius`, as it lands, as `onDie` runs
    /// `doDisableAttack`. `Bomb` for a radius or a time the engine does not hold.
    pub(crate) fn leaflets(
        names: &RulesNames,
        leaflets: IniLeafletDrop,
        area: DeclaredName,
    ) -> Result<Self, PowerDropCause> {
        let kinds = [&names.infantry, &names.vehicle];
        let affects = kinds.map(|kind| FilterData {
            relations: RelationSet::Hostiles,
            tags: vec![tag(kind, false)],
        });
        Ok(Self {
            landing: DisableLanding {
                area,
                modifier: names.emp.clone(),
                disabled_ms: duration(leaflets.disabled_ms)?,
                flying: None,
            },
            write: AreaWrite {
                radius: radius(leaflets.radius)?,
                delay_ms: 0,
                duration_ms: 0,
                affects: AnyOf::new(affects.into()),
            },
        })
    }

    /// The area of the EMP `emp`, its type `area`, of its own object: it reaches any unit within
    /// its `EffectRadius` `StartFadeTime` after it lands, a vehicle or a unit whose spawns are its
    /// weapons, no structure, or a faction structure, and lasts its `Lifetime`. `Bomb` for an EMP
    /// that spares its allies or its player's buildings, which no strike's holds, or a radius or a
    /// time the engine does not hold.
    pub(crate) fn emp(
        names: &RulesNames,
        emp: IniEmp,
        area: DeclaredName,
    ) -> Result<Self, PowerDropCause> {
        if emp.rejects.allies || emp.spares_own_buildings {
            return Err(PowerDropCause::Bomb);
        }
        let filter = |tags: Vec<FilterTag>| FilterData {
            relations: RelationSet::All,
            tags,
        };
        let affects = [
            filter(vec![
                tag(&names.vehicle, false),
                tag(&names.structure, true),
            ]),
            filter(vec![
                tag(&names.spawns_are_the_weapons, false),
                tag(&names.structure, true),
            ]),
            filter(vec![tag(&names.faction_structure, false)]),
        ];
        let flying = [tag(&names.aircraft, false), tag(&names.air_target, false)];
        let killed = flying
            .iter()
            .cloned()
            .chain([tag(&names.emp_hardened, true)]);
        Ok(Self {
            landing: DisableLanding {
                area,
                modifier: names.emp.clone(),
                disabled_ms: duration(emp.disabled_ms)?,
                flying: Some(FlyingCases {
                    killed: TagFilterData::new(killed),
                    spared: TagFilterData::new(flying),
                }),
            },
            write: AreaWrite {
                radius: radius(emp.radius)?,
                delay_ms: duration(emp.fade_ms)?,
                duration_ms: duration(emp.life_ms)?,
                affects: AnyOf::new(affects.into()),
            },
        })
    }
}

impl DisableLanding {
    /// Its table under `[actions]`, of `keys`: a death action that lands its area where its unit
    /// died.
    pub(crate) fn death_table(&self, keys: &ActionKeys) -> TomlTable {
        let mut table = keys.table(&DeathActionData::default());
        let disable = TomlValue::of(&[Applied {
            modifier: AppliedTable {
                id: &self.modifier,
                duration_ms: self.disabled_ms,
            },
        }]);
        let on_hit = match &self.flying {
            None => disable,
            Some(flying) => TomlValue::of(&[First {
                first: [
                    Case {
                        when: Some(&flying.killed),
                        then: TomlValue::of(&[Kill { kill: Fields {} }]),
                    },
                    Case {
                        when: Some(&flying.spared),
                        then: TomlValue::of::<[Kill]>(&[]),
                    },
                    Case {
                        when: None,
                        then: disable,
                    },
                ],
            }]),
        };
        let landing = DiedLanding {
            land: Land {
                area: &self.area,
                on_hit,
            },
            to: "source",
        };
        ListHook::OnResolve.insert(&mut table, TomlValue::of(&[landing]));
        table
    }
}

/// The tag `name`, or its negation.
fn tag(name: &DeclaredName, negated: bool) -> FilterTag {
    FilterTag {
        name: name.clone(),
        negated,
    }
}

/// The milliseconds of `ms`, a time the game reads as whole frames; `Bomb` for one it refuses.
fn duration(ms: f32) -> Result<u64, PowerDropCause> {
    game_time::of_duration(ms).map_err(|_| PowerDropCause::Bomb)
}

/// The meters of `radius`; `Bomb` for none or one the engine does not hold.
fn radius(radius: f32) -> Result<Num, PowerDropCause> {
    let radius = game_float::to_num(radius).ok();
    radius
        .filter(|&radius| radius > Num::ZERO)
        .ok_or(PowerDropCause::Bomb)
}
