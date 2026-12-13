use std::num::NonZeroU32;

use campfire_actions::ActionKeys;
use campfire_codec::{TomlTable, TomlValue};
use campfire_combat::AttackData;
use campfire_common::DeclaredName;
use campfire_projectiles::ProjectileDeliveryData;
use campfire_values::TagFilterData;
use serde::Serialize;

/// An attack as the mode's data writes it, `[actions.weapon_<name>]` (09-zero-hour.md, A weapon
/// converts when it hits one target at once): its numbers, its clip, the projectile it fires,
/// the damage of its radius, its scatter, the pitches it reaches, and the speed of a weapon of
/// no projectile whose damage lands after its shot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ImportedWeapon {
    pub(crate) keys: ActionKeys,
    pub(crate) attack: AttackData,
    /// The projectile it fires, when it fires one.
    pub(crate) delivery: Option<ProjectileDeliveryData>,
    /// The riders its hit kills in a garrison, when its projectile kills any.
    pub(crate) clear: Option<GarrisonClear>,
    /// The modifier its hit leaves, when it poisons or designates.
    pub(crate) mark: Option<ModifierHit>,
    /// Whether its hit disarms, as a weapon of `DISARM` does (04-capabilities/combat.md, A disarm
    /// is an effect).
    pub(crate) disarms: bool,
    /// The units its projectile's end spawns, in their order.
    pub(crate) spawns: Vec<WeaponSpawn>,
}

/// A unit a weapon's end spawns, `spawn` of its `on_end` (04-capabilities/combat.md, A weapon's
/// end may run a list): of the type `unit_type`, on the team `team`, and despawning after a life
/// drawn from the least to the most of `life_ms`, when it has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WeaponSpawn {
    pub(crate) unit_type: DeclaredName,
    pub(crate) team: DeclaredName,
    pub(crate) life_ms: Option<[u64; 2]>,
}

/// The modifier a weapon's hit leaves on a unit of `victims`' tags, from its attacker: a poison's
/// or a designation's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ModifierHit {
    pub(crate) victims: TagFilterData,
    pub(crate) modifier: DeclaredName,
}

/// The riders a weapon's hit kills in a unit of `garrison`'s tags: up to `count` that `riders`
/// selects, as Zero Hour's `GarrisonHitKillCount` kills them (04-capabilities/interaction.md, A hit
/// may clear a container).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GarrisonClear {
    pub(crate) garrison: TagFilterData,
    pub(crate) count: NonZeroU32,
    pub(crate) riders: TagFilterData,
}

impl ImportedWeapon {
    /// Its table under `[actions]`, with its `on_hit` of its clear and its mark, each the first
    /// of one case, which runs at a unit its filter selects, and of its disarm, and its `on_end`
    /// of its spawns, at the point its projectile ended.
    pub(crate) fn table(&self) -> TomlTable {
        #[derive(Debug, Serialize)]
        #[serde(rename_all = "snake_case")]
        enum Hit<'a> {
            First([Case<'a>; 1]),
            #[expect(
                clippy::empty_enum_variants_with_brackets,
                reason = "serde writes a variant of braces as a table, and a unit variant as a string"
            )]
            Disarm {},
        }
        #[derive(Debug, Serialize)]
        struct Case<'a> {
            when: &'a TagFilterData,
            then: [Then<'a>; 1],
        }
        #[derive(Debug, Serialize)]
        #[serde(rename_all = "snake_case")]
        enum Then<'a> {
            Clear {
                count: u32,
                riders: &'a TagFilterData,
            },
            Modifier {
                id: &'a DeclaredName,
            },
        }
        let mut table = match &self.delivery {
            Some(delivery) => self.keys.table_delivering(&self.attack, delivery),
            None => self.keys.table(&self.attack),
        };
        let clear = self.clear.as_ref().map(|clear| Case {
            when: &clear.garrison,
            then: [Then::Clear {
                count: clear.count.get(),
                riders: &clear.riders,
            }],
        });
        let mark = self.mark.as_ref().map(|mark| Case {
            when: &mark.victims,
            then: [Then::Modifier { id: &mark.modifier }],
        });
        let disarm = self.disarms.then_some(Hit::Disarm {});
        let on_hit: Vec<Hit<'_>> = [clear, mark]
            .into_iter()
            .flatten()
            .map(|case| Hit::First([case]))
            .chain(disarm)
            .collect();
        if !on_hit.is_empty() {
            table.insert("on_hit".to_owned(), TomlValue::of(&on_hit));
        }
        if !self.spawns.is_empty() {
            let on_end: Vec<_> = self.spawns.iter().map(WeaponSpawn::effect).collect();
            table.insert("on_end".to_owned(), TomlValue::of(&on_end));
        }
        table
    }
}

impl WeaponSpawn {
    /// Its effect as data writes it, `{ spawn = { unit_type, team, duration_ms, duration_ms_max }
    /// }`, its life's most only past its least.
    pub(super) fn effect(&self) -> SpawnEffect<'_> {
        let ms = |ms: u64| i64::try_from(ms).expect("a life of frames fits an i64");
        SpawnEffect {
            spawn: Spawn {
                unit_type: &self.unit_type,
                team: &self.team,
                duration_ms: self.life_ms.map(|[least, _]| ms(least)),
                duration_ms_max: self
                    .life_ms
                    .filter(|[least, most]| most > least)
                    .map(|[_, most]| ms(most)),
            },
        }
    }
}

/// A spawn's effect as data writes it.
#[derive(Debug, Serialize)]
pub(super) struct SpawnEffect<'a> {
    spawn: Spawn<'a>,
}

/// A spawn's fields as data writes them.
#[derive(Debug, Serialize)]
struct Spawn<'a> {
    unit_type: &'a DeclaredName,
    team: &'a DeclaredName,
    #[serde(skip_serializing_if = "Option::is_none")]
    duration_ms: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    duration_ms_max: Option<i64>,
}
