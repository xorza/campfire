use std::num::NonZeroU32;

use campfire_actions::{ActionKeys, ListHook};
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
    /// The neutron blast its hit is, when it is one.
    pub(crate) neutron: Option<NeutronHit>,
    /// The units its projectile's end spawns, in their order.
    pub(crate) spawns: Vec<WeaponSpawn>,
    /// The attack its projectile's end sets off where it ended, after its spawns, when its
    /// projectile's death sets off a neutron blast.
    pub(crate) detonates: Option<DeclaredName>,
}

/// The neutron blast a hit is, as `NeutronBlastBehavior::neutronBlastToObject` deals it to each
/// object it reaches: every rider of the unit killed, as `killAllContained` kills them, then the
/// unit killed of no killer when one of `killed` selects it, infantry or a vehicle of
/// `CLIFF_JUMPER`, or, when `manned` selects it, a vehicle no drone that is not unmanned yet,
/// given to the team `team` and the modifier `unmanned`, as the shot at a pilot leaves its vehicle
/// (09-zero-hour.md, The neutron blast is a detonation of cases; 09-zero-hour.md, A pilot's death
/// leaves its vehicle to any infantry).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NeutronHit {
    pub(crate) killed: [TagFilterData; 2],
    pub(crate) manned: TagFilterData,
    pub(crate) team: DeclaredName,
    pub(crate) unmanned: DeclaredName,
}

/// A unit a weapon's end spawns, `spawn` of its `on_end` (04-capabilities/combat.md, A weapon's
/// end may run a list): of the type `unit_type`, on the team `team`, and of its `life`, when it
/// has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WeaponSpawn {
    pub(crate) unit_type: DeclaredName,
    pub(crate) team: DeclaredName,
    pub(crate) life: Option<WeaponSpawnLife>,
}

/// A weapon spawn's life: drawn from the least to the most of `ms`, and ending in a death when it
/// `dies`, else with none (04-capabilities/actions.md, A timed charge is a spawn's life).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WeaponSpawnLife {
    pub(crate) ms: [u64; 2],
    pub(crate) dies: bool,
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
    /// of one case, which runs at a unit its filter selects, of its disarm and of its neutron
    /// blast, and its `on_end` of its spawns and its detonation, at the point its projectile
    /// ended.
    pub(crate) fn table(&self) -> TomlTable {
        #[derive(Debug, Serialize)]
        #[serde(rename_all = "snake_case")]
        enum Hit<'a> {
            First(Vec<Case<'a>>),
            #[expect(
                clippy::empty_enum_variants_with_brackets,
                reason = "serde writes a variant of braces as a table, and a unit variant as a string"
            )]
            Disarm {},
            #[expect(
                clippy::empty_enum_variants_with_brackets,
                reason = "serde writes a variant of braces as a table, and a unit variant as a string"
            )]
            Clear {},
        }
        #[derive(Debug, Serialize)]
        struct Case<'a> {
            when: &'a TagFilterData,
            then: Vec<Then<'a>>,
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
            #[expect(
                clippy::empty_enum_variants_with_brackets,
                reason = "serde writes a variant of braces as a table, and a unit variant as a string"
            )]
            Kill {},
            Capture {
                team: &'a DeclaredName,
            },
        }
        #[derive(Debug, Serialize)]
        #[serde(untagged)]
        enum End<'a> {
            Spawn(SpawnEffect<'a>),
            Detonate { detonate: Detonate<'a> },
        }
        #[derive(Debug, Serialize)]
        struct Detonate<'a> {
            weapon: &'a DeclaredName,
        }
        let mut table = match &self.delivery {
            Some(delivery) => self.keys.table_delivering(&self.attack, delivery),
            None => self.keys.table(&self.attack),
        };
        let clear = self.clear.as_ref().map(|clear| Case {
            when: &clear.garrison,
            then: vec![Then::Clear {
                count: clear.count.get(),
                riders: &clear.riders,
            }],
        });
        let mark = self.mark.as_ref().map(|mark| Case {
            when: &mark.victims,
            then: vec![Then::Modifier { id: &mark.modifier }],
        });
        let disarm = self.disarms.then_some(Hit::Disarm {});
        let neutron = self.neutron.iter().flat_map(|blast| {
            let killed = blast.killed.iter().map(|when| Case {
                when,
                then: vec![Then::Kill {}],
            });
            let unmanned = Case {
                when: &blast.manned,
                then: vec![
                    Then::Capture { team: &blast.team },
                    Then::Modifier {
                        id: &blast.unmanned,
                    },
                ],
            };
            [
                Hit::Clear {},
                Hit::First(killed.chain([unmanned]).collect()),
            ]
        });
        let on_hit: Vec<Hit<'_>> = [clear, mark]
            .into_iter()
            .flatten()
            .map(|case| Hit::First(vec![case]))
            .chain(disarm)
            .chain(neutron)
            .collect();
        if !on_hit.is_empty() {
            ListHook::OnHit.insert(&mut table, TomlValue::of(&on_hit));
        }
        let spawns = self.spawns.iter().map(|spawn| End::Spawn(spawn.effect()));
        let detonates = self.detonates.iter().map(|weapon| End::Detonate {
            detonate: Detonate { weapon },
        });
        let on_end: Vec<End<'_>> = spawns.chain(detonates).collect();
        if !on_end.is_empty() {
            ListHook::OnEnd.insert(&mut table, TomlValue::of(&on_end));
        }
        table
    }
}

impl WeaponSpawn {
    /// Its effect as data writes it, `{ spawn = { unit_type, team, duration_ms, duration_ms_max,
    /// dies } }`, its life's most only past its least, and `dies` only when it dies.
    pub(super) fn effect(&self) -> SpawnEffect<'_> {
        let ms = |ms: u64| i64::try_from(ms).expect("a life of frames fits an i64");
        let life = self.life.map(|life| life.ms);
        SpawnEffect {
            spawn: Spawn {
                unit_type: &self.unit_type,
                team: &self.team,
                duration_ms: life.map(|[least, _]| ms(least)),
                duration_ms_max: life
                    .filter(|[least, most]| most > least)
                    .map(|[_, most]| ms(most)),
                dies: self.life.is_some_and(|life| life.dies),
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
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    dies: bool,
}
