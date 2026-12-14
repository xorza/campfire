use std::collections::BTreeMap;
use std::num::NonZeroU8;

use campfire_abilities::CastData;
use campfire_actions::{ActionKeys, ActionRange, CooldownHolder, RangeField, Targeting};
use campfire_areas::AreaDeliveryData;
use campfire_codec::{TomlTable, TomlValue};
use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_projectiles::ProjectileDeliveryData;
use campfire_units::Tether;
use campfire_values::{
    FilterData, FilterTag, Number, Param, ParamRef, Ranked, Scalar, Scaling, Stat, TagFilterData,
    TextId,
};
use serde::Serialize;

use crate::zero_hour::error::NameError;
use crate::zero_hour::format::ini::object_ini::ini_auto_heal::IniAutoHeal;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::stages::production_import::power_landing::PowerLanding;
use crate::zero_hour::stages::production_import::power_spawn::PowerSpawn;
use crate::zero_hour::stages::production_import::power_steal::PowerSteal;

/// The param of a power's cast that its heal reads, its building's stat of the power's heal.
const HEAL: &str = "heal";

/// The section of a special power the import converts to a cast of its building (09-zero-hour.md, A
/// power is a cast of its building; 09-zero-hour.md, The import converts a marker's burst;
/// 09-zero-hour.md, A ping is a scan; 09-zero-hour.md, The Scud Storm is an attack its power
/// orders; 09-zero-hour.md, The Nuclear Missile is a cast of its missile), its keys cast at a
/// point anywhere, of its `ReloadTime`: an area of its marker's type that heals each unit it
/// reaches by its building's stat of the power's heal, or that only sees, by its type's sight, as
/// a scan; its building's attack of the point for `shots`, holding the modifier `modifier`, its
/// slot's lock; a missile of its game's weapon `weapon`, of its projectile type `missile`, whose
/// end spawns `blast`; or a beam of the type `beam` at the point, tied to its building, which
/// leaves after `life_ms` (09-zero-hour.md, The Particle Cannon's beam is a unit its building
/// drives); or a frenzy's area at the point, of its level (other-powers.md, A frenzy is an area's
/// timed modifier); or a steal from the player of a unit of `targets` anywhere, of its level
/// (other-powers.md, A cash hack is a steal); or a sweep of the point by its caster
/// (other-powers.md, An ambulance cleans what its scan finds).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PowerCast {
    Heal {
        area: DeclaredName,
        stat: Stat,
    },
    Scan {
        area: DeclaredName,
    },
    Attack {
        modifier: DeclaredName,
        shots: NonZeroU8,
    },
    Missile {
        weapon: String,
        missile: DeclaredName,
        blast: BlastSpawn,
    },
    Beam {
        beam: DeclaredName,
        life_ms: u64,
    },
    Landing(PowerLanding),
    Spawn(PowerSpawn),
    Steal {
        targets: FilterData,
        steal: PowerSteal,
    },
    /// A spy's, of no target, which gives its caster `modifier`.
    Spy {
        modifier: DeclaredName,
    },
    Sweep(PowerSweep),
}

/// A sweep a power's caster runs about its point: it takes what its scan takes within `reach`
/// of it, scanning each `scan_ms` (04-capabilities/control.md, A guard may sweep an area).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct PowerSweep {
    pub(crate) reach: Num,
    pub(crate) scan_ms: u64,
}

/// The blast a neutron missile's end spawns on its caster's team: a unit of the type `unit_type`
/// that dies after a life drawn from the least to the most of `life_ms`, its slow death's
/// midpoint, as `SlowDeathBehavior::beginSlowDeath` draws it (09-zero-hour.md, A neutron
/// missile's death is an object of its blasts).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BlastSpawn {
    pub(crate) unit_type: DeclaredName,
    pub(crate) life_ms: [u64; 2],
}

/// When a power's cast may be cast again: `reload_ms` after a use, of a timer its player keeps
/// for all its casters under `SharedSyncedTimer`, else of its caster's own; and whether every
/// player sees it, `PublicTimer`, which a timer its player keeps drops, a loss.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PowerReload {
    pub(crate) reload_ms: u32,
    pub(crate) holder: CooldownHolder,
    pub(crate) public: bool,
}

/// The names a power's conversion gives: its cast's id, the tag its building holds while its
/// player has the power's science, and the stat of its heal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PowerNames {
    pub(crate) id: DeclaredName,
    pub(crate) tag: DeclaredName,
    pub(crate) heal: Stat,
}

impl PowerReload {
    /// The keys of a power's cast at a point anywhere, ready again as it says, cast while its
    /// caster's tags pass `when`, its message `message`, of no params. A caster's own timer starts
    /// as it comes and waits while it is disabled (04-capabilities/actions.md, An action may start
    /// cooling), and every player sees it under `PublicTimer` (04-capabilities/actions.md, A
    /// cooldown may be public).
    pub(crate) fn keys(self, when: Option<TagFilterData>, message: &str) -> ActionKeys {
        let own = self.holder == CooldownHolder::Unit;
        ActionKeys {
            name: TextId::new(message),
            range: Some(Ranked::One(RangeField::Range(ActionRange::Global))),
            cooldown_ms: Some(Ranked::One(Number::from(i64::from(self.reload_ms)))),
            cooldown_holder: self.holder,
            starts_cooling: own,
            cooldown_waits: own,
            public: own && self.public,
            when,
            ..ActionKeys::new(Targeting::Point)
        }
    }
}

impl PowerNames {
    /// The test of the tag its building holds while its player has the power's science.
    pub(crate) fn when(&self) -> TagFilterData {
        TagFilterData::new([FilterTag {
            name: self.tag.clone(),
            negated: false,
        }])
    }

    /// The id of the cast of its `variant`-th lists: its own for the first, else its id of the
    /// variant's place from 1; none past the most a name holds.
    pub(crate) fn variant(&self, variant: usize) -> Option<DeclaredName> {
        if variant == 0 {
            return Some(self.id.clone());
        }
        DeclaredName::new(&format!("{}_{}", self.id.as_str(), variant + 1))
    }

    /// The names of the power `power`, as the game names it; an error for one past the most a name
    /// holds.
    pub(crate) fn of(power: &str) -> Result<Self, NameError> {
        let name = ImportName::latin(power);
        let id = name.id("power")?;
        let heal = format!("{}_heal", id.as_str());
        let heal = Stat::named(&heal).ok_or(NameError::TooLong(heal))?;
        Ok(Self {
            tag: id.clone(),
            id,
            heal,
        })
    }

    /// Adds to `perks`, the modifiers of the sciences' perks by the perks' names, what the
    /// power's sciences give their player's units for it: its first science's, `first`, gives
    /// its tag and its marker's heal, and each of `upgrades`, a science and its marker's heal,
    /// what its heal holds past the one below it. A perk keeps what other powers of its science
    /// gave it, as each power's tag and stat are its own, and a power gives once.
    pub(crate) fn give(
        &self,
        perks: &mut BTreeMap<DeclaredName, ImportedModifier>,
        first: (DeclaredName, &IniAutoHeal),
        upgrades: &[(DeclaredName, &IniAutoHeal)],
    ) {
        let (science, heal) = first;
        self.add_heal(perks, science.clone(), heal.amount);
        self.grant(perks, science);
        let mut ordered: Vec<_> = upgrades.iter().collect();
        ordered.sort_by_key(|(_, heal)| heal.amount);
        let mut below = heal.amount;
        for (science, heal) in ordered {
            self.add_heal(perks, science.clone(), heal.amount - below);
            below = heal.amount;
        }
    }

    /// Has the perk `science` of `perks` give the power's tag, which its cast tests.
    pub(crate) fn grant(
        &self,
        perks: &mut BTreeMap<DeclaredName, ImportedModifier>,
        science: DeclaredName,
    ) {
        perks
            .entry(science)
            .or_default()
            .tags
            .push(self.tag.clone());
    }

    /// Has the perk `science` of `perks` add `amount` to the power's heal.
    fn add_heal(
        &self,
        perks: &mut BTreeMap<DeclaredName, ImportedModifier>,
        science: DeclaredName,
        amount: i32,
    ) {
        let amount = Number::Value(Scalar::Int(i64::from(amount)));
        let modifier = perks.entry(science).or_default();
        modifier.stats.insert(self.heal.clone(), amount.into());
    }
}

impl PowerCast {
    /// Its keys, cast while its caster's tags pass `when`, ready again as `reload` says, its
    /// message `message`: of a heal, the param of its stat; of a steal, at a unit of its targets;
    /// of a spy, of no target.
    pub(crate) fn keys(
        &self,
        when: Option<TagFilterData>,
        reload: PowerReload,
        message: &str,
    ) -> ActionKeys {
        let params = match self {
            Self::Heal { stat, .. } => {
                let heal = Scaling {
                    base: Ranked::One(Num::ZERO),
                    per_level: Num::ZERO,
                    bonus: BTreeMap::new(),
                    ratios: BTreeMap::from([(stat.clone(), Num::ONE)]),
                };
                BTreeMap::from([(
                    DeclaredName::new(HEAL).expect("a param's name"),
                    Param::Scaling(heal),
                )])
            }
            Self::Scan { .. }
            | Self::Attack { .. }
            | Self::Missile { .. }
            | Self::Beam { .. }
            | Self::Landing(_)
            | Self::Spawn(_)
            | Self::Steal { .. }
            | Self::Spy { .. }
            | Self::Sweep(_) => BTreeMap::new(),
        };
        let targeting = match self {
            Self::Steal { targets, .. } => Targeting::Unit(vec![targets.clone()]),
            Self::Spy { .. } => Targeting::None,
            Self::Heal { .. }
            | Self::Scan { .. }
            | Self::Attack { .. }
            | Self::Missile { .. }
            | Self::Beam { .. }
            | Self::Landing(_)
            | Self::Spawn(_)
            | Self::Sweep(_) => Targeting::Point,
        };
        ActionKeys {
            params,
            targeting,
            ..reload.keys(when, message)
        }
    }

    /// Its table under `[actions]`: `keys`, a cast's section, and of an area its delivery, and of
    /// a heal, the heal each unit its area reaches takes; of an attack, the attack of its point;
    /// of a missile, its delivery and its blast's spawn where it ends; of a beam, its spawn at its
    /// point, tied to its caster; of a steal, its steal of its level; of a spy, its modifier on its
    /// caster; of a sweep, its caster's sweep of its point.
    pub(crate) fn table(&self, keys: &ActionKeys) -> TomlTable {
        #[derive(Debug, Serialize)]
        struct OnHit<'a> {
            heal: Heal<'a>,
        }
        #[derive(Debug, Serialize)]
        struct Heal<'a> {
            amount: &'a Number,
        }
        #[derive(Debug, Serialize)]
        struct OnResolve<'a> {
            attack: Attack<'a>,
        }
        #[derive(Debug, Serialize)]
        struct Attack<'a> {
            modifier: &'a DeclaredName,
            shots: NonZeroU8,
        }
        #[derive(Debug, Serialize)]
        struct OnEnd<'a> {
            spawn: Spawn<'a>,
        }
        #[derive(Debug, Serialize)]
        struct Spawn<'a> {
            unit_type: &'a DeclaredName,
            duration_ms: u64,
            #[serde(skip_serializing_if = "Option::is_none")]
            duration_ms_max: Option<u64>,
            dies: bool,
            #[serde(skip_serializing_if = "Option::is_none")]
            tethered: Option<Tether>,
        }
        #[derive(Debug, Serialize)]
        struct OnSpawn<'a> {
            spawn: Spawn<'a>,
        }
        #[derive(Debug, Serialize)]
        struct OnSource<'a> {
            modifier: Modifier<'a>,
            to: &'static str,
        }
        #[derive(Debug, Serialize)]
        struct Modifier<'a> {
            id: &'a DeclaredName,
        }
        let area = match self {
            Self::Heal { area, .. } | Self::Scan { area } => area,
            Self::Missile { missile, blast, .. } => {
                let delivery = ProjectileDeliveryData::one(missile.clone());
                let mut table = keys.table_delivering(&CastData {}, &delivery);
                let [least, most] = blast.life_ms;
                let on_end = [OnEnd {
                    spawn: Spawn {
                        unit_type: &blast.unit_type,
                        duration_ms: least,
                        duration_ms_max: (most > least).then_some(most),
                        dies: true,
                        tethered: None,
                    },
                }];
                table.insert("on_end".to_owned(), TomlValue::of(&on_end));
                return table;
            }
            Self::Beam { beam, life_ms } => {
                let mut table = keys.table(&CastData {});
                let on_resolve = [OnSpawn {
                    spawn: Spawn {
                        unit_type: beam,
                        duration_ms: *life_ms,
                        duration_ms_max: None,
                        dies: false,
                        tethered: Some(Tether::Leaves),
                    },
                }];
                table.insert("on_resolve".to_owned(), TomlValue::of(&on_resolve));
                return table;
            }
            Self::Landing(landing) => {
                let mut table = keys.table(&CastData {});
                table.insert("on_resolve".to_owned(), landing.on_resolve());
                return table;
            }
            Self::Spawn(spawn) => {
                let mut table = keys.table(&CastData {});
                table.insert("on_resolve".to_owned(), spawn.on_resolve());
                return table;
            }
            Self::Steal { steal, .. } => {
                let mut table = keys.table(&CastData {});
                table.insert("on_resolve".to_owned(), steal.on_resolve());
                return table;
            }
            Self::Spy { modifier } => {
                let mut table = keys.table(&CastData {});
                let on_resolve = [OnSource {
                    modifier: Modifier { id: modifier },
                    to: "source",
                }];
                table.insert("on_resolve".to_owned(), TomlValue::of(&on_resolve));
                return table;
            }
            Self::Sweep(sweep) => {
                #[derive(Debug, Serialize)]
                struct OnSweep<'a> {
                    sweep: &'a PowerSweep,
                }
                let mut table = keys.table(&CastData {});
                let on_resolve = [OnSweep { sweep }];
                table.insert("on_resolve".to_owned(), TomlValue::of(&on_resolve));
                return table;
            }
            Self::Attack { modifier, shots } => {
                let mut table = keys.table(&CastData {});
                let on_resolve = [OnResolve {
                    attack: Attack {
                        modifier,
                        shots: *shots,
                    },
                }];
                table.insert("on_resolve".to_owned(), TomlValue::of(&on_resolve));
                return table;
            }
        };
        let delivery = AreaDeliveryData { area: area.clone() };
        let mut table = keys.table_delivering(&CastData {}, &delivery);
        if matches!(self, Self::Scan { .. }) {
            return table;
        }
        let amount = Number::Param(ParamRef {
            param: DeclaredName::new(HEAL).expect("a param's name"),
        });
        let on_hit = [OnHit {
            heal: Heal { amount: &amount },
        }];
        table.insert("on_hit".to_owned(), TomlValue::of(&on_hit));
        table
    }
}
