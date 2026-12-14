use campfire_actions::{ActionKeys, Targeting};
use campfire_codec::{TomlTable, TomlValue};
use campfire_combat::DeathActionData;
use campfire_common::DeclaredName;
use campfire_values::TagFilterData;
use serde::Serialize;

use crate::zero_hour::format::ini::death_type::{DeathType, DeathTypes};
use crate::zero_hour::stages::combat_import::imported_weapon::WeaponSpawn;

/// A weapon its type fires at its place as it dies: the action of its attack, none for one that
/// strikes no unit, the spawns of the objects it creates there, the deaths it fires on, and the
/// test of its unit's tags it fires under, none for none, as a `FireWeaponWhenDeadBehavior` tests
/// its upgrades, and whether it goes off past its host's body, as a booby trap's does
/// (09-zero-hour.md, A death weapon is a death action; 04-capabilities/actions.md, A booby
/// trap goes off as its building is used).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DeathFire {
    pub(crate) strike: Option<DeclaredName>,
    pub(crate) spawns: Vec<WeaponSpawn>,
    pub(crate) deaths: DeathTypes,
    pub(crate) when: Option<TagFilterData>,
    pub(crate) past_host: bool,
}

/// A listed effect of a death action, `{ <effect>, to = "source" }`, about the dead unit.
#[derive(Debug, Serialize)]
struct AtSource<T> {
    #[serde(flatten)]
    effect: T,
    to: &'static str,
}

/// A detonation's effect as data writes it, `{ detonate = { weapon, past_host } }`.
#[derive(Debug, Serialize)]
pub(crate) struct Detonation<'a> {
    detonate: Detonate<'a>,
}

#[derive(Debug, Serialize)]
struct Detonate<'a> {
    weapon: &'a DeclaredName,
    #[serde(skip_serializing_if = "is_false")]
    past_host: bool,
}

/// Whether `on` is false, as a flag of no default is left out.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's `skip_serializing_if` passes the field by reference"
)]
const fn is_false(on: &bool) -> bool {
    !*on
}

impl<'a> Detonation<'a> {
    /// The detonation of `weapon`, about the body of its unit's host under `past_host`.
    pub(crate) const fn of(weapon: &'a DeclaredName, past_host: bool) -> Self {
        Self {
            detonate: Detonate { weapon, past_host },
        }
    }
}

impl DeathFire {
    /// The table of its death action: of no target, of its deaths' kinds, none for every death,
    /// of its test, which detonates its attack about its unit, then spawns its objects there
    /// (04-capabilities/combat.md, A death action may test the kind; 04-capabilities/combat.md, A
    /// detonation is an effect).
    pub(crate) fn table(&self) -> TomlTable {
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
        let mut listed: Vec<TomlValue> = Vec::with_capacity(1 + self.spawns.len());
        if let Some(weapon) = &self.strike {
            let detonate = Detonation::of(weapon, self.past_host);
            listed.push(TomlValue::of(&Self::at_source(detonate)));
        }
        for spawn in &self.spawns {
            listed.push(TomlValue::of(&Self::at_source(spawn.effect())));
        }
        table.insert("on_resolve".to_owned(), TomlValue::of(&listed));
        table
    }

    const fn at_source<T>(effect: T) -> AtSource<T> {
        AtSource {
            effect,
            to: "source",
        }
    }
}
