use campfire_abilities::CastData;
use campfire_actions::{
    ActionKeys, ActionRange, ChannelData, ListHook, RangeField, Targeting, TetheredEnd,
};
use campfire_codec::{TomlTable, TomlValue};
use campfire_common::DeclaredName;
use campfire_interaction::UseActionData;
use campfire_math::{Distance, Num};
use campfire_projectiles::ProjectileDeliveryData;
use campfire_units::{Stick, Tether};
use campfire_values::{Number, Ranked, TagFilterData, TextId};
use serde::Serialize;

/// A special ability's cast (09-zero-hour.md, A special ability is a cast): of its
/// unit at what `targeting` picks, a unit of its filters `range` meters off, or none, that
/// resolves after `windup_ms`, its unpack and its preparation, and is ready again `reload_ms`
/// after, its power's `ReloadTime` of its unit's own timer; what it does as it resolves, and
/// again at each tick of its persistence, how far its unit then walks back from its target,
/// whether its unit is spent as it resolves, and its action's kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AbilityCast {
    pub(crate) targeting: Targeting,
    pub(crate) range: ActionRange,
    pub(crate) windup_ms: u64,
    pub(crate) reload_ms: u32,
    pub(crate) persists: Option<Persistence>,
    pub(crate) effect: AbilityEffect,
    pub(crate) withdraw: Option<Distance>,
    pub(crate) spending: Spending,
    pub(crate) kind: AbilityKind,
}

/// What an ability's action is: a special power's cast its unit's command runs, which charges as its
/// unit comes, a weapon's one shot its command fires, a cast too, loaded as its unit comes, or the
/// use of an object a user's use slot runs at it (09-zero-hour.md, A pilot's death leaves its
/// vehicle to any infantry).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AbilityKind {
    Cast,
    Shot,
    Use,
}

/// Whether a cast's unit stays as its cast resolves, or leaves, as a crate collide destroys its
/// object (09-zero-hour.md, A sabotage is a cast that spends its unit;
/// 09-zero-hour.md, A hijack captures and spends its unit; 09-zero-hour.md, A car bomb is
/// a cast).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Spending {
    Kept,
    Spent,
}

/// How an ability of a `PersistentPrepTime` repeats its effect: a channel of no end that ticks
/// each `tick_ms`, its `PersistentPrepTime`, and winds down its `PackTime`, `pack_ms`, as an order
/// cuts it (09-zero-hour.md, Persistence is a channel's tick;
/// 09-zero-hour.md, The pack is the channel's wind-down).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Persistence {
    pub(crate) tick_ms: u64,
    pub(crate) pack_ms: u64,
}

/// What an ability's cast does at its target, of its power's `Enum`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AbilityEffect {
    /// Captures it for the team `team`, of no player, or its unit's side when none
    /// (04-capabilities/interaction.md, A capture is an effect), then holds the modifier
    /// `modifier`, of no end, when it names one: as a shot kills a vehicle's pilot, for the
    /// neutral team (09-zero-hour.md, A pilot's death leaves its vehicle to any infantry), and as
    /// a Terrorist makes a car bomb (09-zero-hour.md, A car bomb is a cast).
    Capture {
        team: Option<DeclaredName>,
        modifier: Option<DeclaredName>,
    },
    /// Holds the modifier `modifier`, which disables, for `duration_ms`
    /// (09-zero-hour.md, A hack disables for its time).
    Hack {
        modifier: DeclaredName,
        duration_ms: u64,
    },
    /// Steals `amount` of the resource `resource` from its player for its unit's
    /// (04-capabilities/actions.md, A steal moves money between players).
    Steal { resource: DeclaredName, amount: u32 },
    /// Cuts its player's power for `duration_ms` (04-capabilities/production.md, An outage cuts a
    /// player's power).
    Outage { duration_ms: u64 },
    /// Starts again the cooldown of each of its casts.
    Recharge,
    /// Deals it `amount` of the damage kind `kind`.
    Damage { kind: DeclaredName, amount: u32 },
    /// The effect of the first of `cases` whose tags it holds (09-zero-hour.md, A
    /// sabotage is a cast that spends its unit).
    First(Vec<EffectCase>),
    /// Captures it for its unit's side and purges the modifiers that grant the tag `tag`, as an
    /// infantry crews an unmanned vehicle.
    Crew { tag: DeclaredName },
    /// Its unit's attack target, which its unit attacks holding the modifier `modifier`, its
    /// slot's lock (09-zero-hour.md, A laser lock is an assist of the unit's own).
    Attack { modifier: DeclaredName },
    /// A unit of `unit_type` stuck to it as `stick` says, of its unit's side, tethered to its unit
    /// as `tethered` ends it, none for the charges that outlive their maker, and dying after
    /// `life_ms`, a draw between its least and most, when it has one (04-capabilities/actions.md, A
    /// charge is a unit stuck to its target; 04-capabilities/actions.md, A booby trap goes off as
    /// its building is used).
    Plant {
        unit_type: DeclaredName,
        stick: Stick,
        life_ms: Option<[u64; 2]>,
        tethered: Option<Tether>,
    },
    /// The death of each unit of `unit_type` tethered to its unit (04-capabilities/actions.md, A
    /// remote charge waits for its maker).
    Detonate { unit_type: DeclaredName },
    /// Its unit seen as it is seen, until its unit's attack target stands within `reveal_range`
    /// of it, when it gives one (04-capabilities/vision.md, A disguise is a look and a pass).
    Disguise { reveal_range: Option<Distance> },
    /// Its unit's sweep of it: what its unit's scan takes within `reach` of it, scanning each
    /// `scan_ms` (04-capabilities/control.md, A guard may sweep an area).
    Sweep { reach: Num, scan_ms: u64 },
    /// Nothing at it: its delivery, a projectile of the type `bomb`, falls from where its unit
    /// stands (09-zero-hour.md, A flier may drop a bomb).
    Drop { bomb: DeclaredName },
}

/// A case of a `First`: its effect at a unit whose tags pass `when`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EffectCase {
    pub(crate) when: TagFilterData,
    pub(crate) effect: AbilityEffect,
}

/// An effect of a list as the import writes it: its table, and whom it applies to when that is
/// its acting unit.
#[derive(Debug, Serialize)]
struct Listed<'a> {
    #[serde(flatten)]
    effect: Effect<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    to: Option<To>,
}

/// Whom an effect applies to, when that is not the unit its list reached.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum To {
    Source,
}

/// An effect's table, by its key.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
enum Effect<'a> {
    Capture {
        #[serde(skip_serializing_if = "Option::is_none")]
        team: Option<&'a DeclaredName>,
    },
    Modifier {
        id: &'a DeclaredName,
        #[serde(skip_serializing_if = "Option::is_none")]
        duration_ms: Option<u64>,
    },
    Purge {
        tag: &'a DeclaredName,
    },
    Steal {
        name: &'a DeclaredName,
        amount: u32,
    },
    Outage {
        duration_ms: u64,
    },
    #[expect(
        clippy::empty_enum_variants_with_brackets,
        reason = "serde writes a variant of braces as a table, as the effect's data reads it"
    )]
    Recharge {},
    Damage {
        kind: &'a DeclaredName,
        amount: u32,
    },
    Attack {
        modifier: &'a DeclaredName,
    },
    First(Vec<Case<'a>>),
    #[expect(
        clippy::empty_enum_variants_with_brackets,
        reason = "serde writes a variant of braces as a table, as the effect's data reads it"
    )]
    Remove {},
    Spawn {
        unit_type: &'a DeclaredName,
        #[serde(skip_serializing_if = "Option::is_none")]
        duration_ms: Option<u64>,
        #[serde(skip_serializing_if = "Option::is_none")]
        duration_ms_max: Option<u64>,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        dies: bool,
        stick: Stick,
        #[serde(skip_serializing_if = "Option::is_none")]
        tethered: Option<Tether>,
    },
    EndTethered {
        unit_type: &'a DeclaredName,
        end: TetheredEnd,
    },
    Disguise {
        #[serde(skip_serializing_if = "Option::is_none")]
        reveal_range: Option<Distance>,
    },
    Sweep {
        reach: Num,
        scan_ms: u64,
    },
    Withdraw {
        distance: Distance,
    },
}

/// A case of a `first`, as its table writes it.
#[derive(Debug, Serialize)]
struct Case<'a> {
    when: &'a TagFilterData,
    then: Vec<Listed<'a>>,
}

impl AbilityEffect {
    /// Whether it sets off the traps on its target in its place: a capture's, a car bomb's
    /// among them, and a plant's, as `SpecialAbilityUpdate` and `ConvertToCarBombCrateCollide`
    /// call `checkAndDetonateBoobyTrap` (04-capabilities/actions.md, A booby trap goes off as its
    /// building is used).
    const fn trips(&self) -> bool {
        matches!(self, Self::Capture { .. } | Self::Plant { .. })
    }

    /// Its effects at the unit the list reached.
    fn list(&self) -> Vec<Listed<'_>> {
        let at = |effect| Listed { effect, to: None };
        let effect = match self {
            Self::Capture { team, modifier } => {
                let captured = at(Effect::Capture {
                    team: team.as_ref(),
                });
                let held = modifier.as_ref().map(|id| {
                    at(Effect::Modifier {
                        id,
                        duration_ms: None,
                    })
                });
                return [captured].into_iter().chain(held).collect();
            }
            Self::Hack {
                modifier,
                duration_ms,
            } => Effect::Modifier {
                id: modifier,
                duration_ms: Some(*duration_ms),
            },
            Self::Steal { resource, amount } => Effect::Steal {
                name: resource,
                amount: *amount,
            },
            Self::Outage { duration_ms } => Effect::Outage {
                duration_ms: *duration_ms,
            },
            Self::Recharge => Effect::Recharge {},
            Self::Damage { kind, amount } => Effect::Damage {
                kind,
                amount: *amount,
            },
            Self::First(cases) => {
                let cases = cases.iter().map(|case| Case {
                    when: &case.when,
                    then: case.effect.list(),
                });
                Effect::First(cases.collect())
            }
            Self::Crew { tag } => {
                let captured = Effect::Capture { team: None };
                return vec![at(captured), at(Effect::Purge { tag })];
            }
            Self::Attack { modifier } => Effect::Attack { modifier },
            Self::Plant {
                unit_type,
                stick,
                life_ms,
                tethered,
            } => Effect::Spawn {
                unit_type,
                duration_ms: life_ms.map(|[least, _]| least),
                duration_ms_max: life_ms.and_then(|[least, most]| (most > least).then_some(most)),
                dies: life_ms.is_some(),
                stick: *stick,
                tethered: *tethered,
            },
            Self::Detonate { unit_type } => {
                let kill = Effect::EndTethered {
                    unit_type,
                    end: TetheredEnd::Dies,
                };
                return vec![Listed {
                    effect: kill,
                    to: Some(To::Source),
                }];
            }
            Self::Disguise { reveal_range } => Effect::Disguise {
                reveal_range: *reveal_range,
            },
            Self::Sweep { reach, scan_ms } => Effect::Sweep {
                reach: *reach,
                scan_ms: *scan_ms,
            },
            Self::Drop { .. } => return Vec::new(),
        };
        vec![at(effect)]
    }
}

impl AbilityCast {
    /// Its keys, cast while its unit's tags pass `when`, its name `message`, none for an action no
    /// button shows.
    pub(crate) fn keys(&self, when: Option<TagFilterData>, message: Option<&str>) -> ActionKeys {
        let ms = |ms: u64| {
            let ms = i64::try_from(ms).expect("a time the import holds");
            (ms > 0).then(|| Ranked::One(Number::from(ms)))
        };
        let channel = self.persists.map(|persists| ChannelData {
            duration_ms: None,
            tick_ms: Ranked::One(Number::from(
                i64::try_from(persists.tick_ms).expect("a time the import holds"),
            )),
            damage_interrupts: false,
            windup_spread: None,
            wind_down_ms: ms(persists.pack_ms),
            pays: None,
        });
        // A unit's power charges as it comes and waits while it is disabled
        // (04-capabilities/actions.md, An action may start cooling).
        let charges = self.reload_ms > 0 && self.kind == AbilityKind::Cast;
        ActionKeys {
            name: message.and_then(TextId::new),
            range: Some(Ranked::One(RangeField::Range(self.range))),
            windup_ms: ms(self.windup_ms),
            cooldown_ms: ms(u64::from(self.reload_ms)),
            starts_cooling: charges,
            cooldown_waits: charges,
            channel,
            when,
            trips: self.effect.trips(),
            ..ActionKeys::new(self.targeting.clone())
        }
    }

    /// Its table under `[actions]`, of `keys`: a cast's section, with a drop's delivery, and its
    /// effects at its target as it resolves, then its unit's withdrawal from it when it has one
    /// (04-capabilities/control.md, A caster may withdraw from what it reached) and the removal
    /// of its unit when it is spent, and, while it persists, at each tick, each list of none left
    /// out.
    pub(crate) fn table(&self, keys: &ActionKeys) -> TomlTable {
        let mut table = match (self.kind, &self.effect) {
            (AbilityKind::Cast, AbilityEffect::Drop { bomb }) => {
                let delivery = ProjectileDeliveryData::one(bomb.clone());
                keys.table_delivering(&CastData {}, &delivery)
            }
            (AbilityKind::Cast | AbilityKind::Shot, _) => keys.table(&CastData {}),
            (AbilityKind::Use, _) => keys.table(&UseActionData {}),
        };
        let mut list = self.effect.list();
        if self.persists.is_some() && !list.is_empty() {
            ListHook::OnChannelTick.insert(&mut table, TomlValue::of(&list));
        }
        if let Some(distance) = self.withdraw {
            list.push(Listed {
                effect: Effect::Withdraw { distance },
                to: None,
            });
        }
        if self.spending == Spending::Spent {
            list.push(Listed {
                effect: Effect::Remove {},
                to: Some(To::Source),
            });
        }
        if !list.is_empty() {
            ListHook::OnResolve.insert(&mut table, TomlValue::of(&list));
        }
        table
    }
}
