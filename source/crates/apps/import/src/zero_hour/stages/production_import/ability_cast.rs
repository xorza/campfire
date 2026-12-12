use campfire_abilities::CastData;
use campfire_actions::{ActionKeys, ActionRange, ChannelData, RangeField, Targeting};
use campfire_codec::{TomlTable, TomlValue};
use campfire_common::DeclaredName;
use campfire_interaction::UseActionData;
use campfire_values::{FilterData, Number, Ranked, TagFilterData, TextId};
use serde::Serialize;

/// A special ability's cast (capture-hack-and-sabotage.md, A special ability is a cast): of its
/// unit at a unit of `targets`, `range` meters off, that resolves after `windup_ms`, its unpack
/// and its preparation, and is ready again `reload_ms` after, its power's `ReloadTime` of its
/// unit's own timer; what it does as it resolves, and again at each tick of its persistence,
/// whether its unit is spent as it resolves, and its action's kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AbilityCast {
    pub(crate) targets: Vec<FilterData>,
    pub(crate) range: ActionRange,
    pub(crate) windup_ms: u64,
    pub(crate) reload_ms: u32,
    pub(crate) persists: Option<Persistence>,
    pub(crate) effect: AbilityEffect,
    pub(crate) spending: Spending,
    pub(crate) kind: AbilityKind,
}

/// The action kind of an ability's action: a cast its unit's command runs, or the use of an object
/// a user's use slot runs at it (capture-hack-and-sabotage.md, A pilot's death leaves its vehicle
/// to any infantry).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AbilityKind {
    Cast,
    Use,
}

/// Whether a cast's unit stays as its cast resolves, or leaves, as a crate collide destroys its
/// object (capture-hack-and-sabotage.md, A sabotage is a cast that spends its unit;
/// capture-hack-and-sabotage.md, A hijack captures and spends its unit).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Spending {
    Kept,
    Spent,
}

/// How an ability of a `PersistentPrepTime` repeats its effect: a channel of no end that ticks
/// each `tick_ms`, its `PersistentPrepTime`, and winds down its `PackTime`, `pack_ms`, as an order
/// cuts it (capture-hack-and-sabotage.md, Persistence is a channel's tick;
/// capture-hack-and-sabotage.md, The pack is the channel's wind-down).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Persistence {
    pub(crate) tick_ms: u64,
    pub(crate) pack_ms: u64,
}

/// What an ability's cast does at its target, of its power's `Enum`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AbilityEffect {
    /// Captures it for its unit's side (capture-hack-and-sabotage.md, A capture is an effect).
    Capture,
    /// Holds the modifier `modifier`, which disables, for `duration_ms`
    /// (capture-hack-and-sabotage.md, A hack disables for its time).
    Hack {
        modifier: DeclaredName,
        duration_ms: u64,
    },
    /// Steals `amount` of the resource `resource` from its player for its unit's
    /// (capture-hack-and-sabotage.md, A steal moves money between players).
    Steal { resource: DeclaredName, amount: u32 },
    /// Cuts its player's power for `duration_ms` (capture-hack-and-sabotage.md, A sabotage cuts
    /// its player's power).
    Outage { duration_ms: u64 },
    /// Starts again the cooldown of each of its casts.
    Recharge,
    /// Deals it `amount` of the damage kind `kind`.
    Damage { kind: DeclaredName, amount: u32 },
    /// The effect of the first of `cases` whose tags it holds (capture-hack-and-sabotage.md, A
    /// sabotage is a cast that spends its unit).
    First(Vec<EffectCase>),
    /// Captures it for the team `team`, of no player, and holds the modifier `modifier`, of no
    /// end, as a shot kills a vehicle's pilot (capture-hack-and-sabotage.md, A pilot's death
    /// leaves its vehicle to any infantry).
    Unman {
        team: DeclaredName,
        modifier: DeclaredName,
    },
    /// Captures it for its unit's side and purges the modifiers that grant the tag `tag`, as an
    /// infantry crews an unmanned vehicle.
    Crew { tag: DeclaredName },
    /// Its unit's attack target, which its unit attacks holding the modifier `modifier`, its
    /// slot's lock (capture-hack-and-sabotage.md, A laser lock is an assist of the unit's own).
    Attack { modifier: DeclaredName },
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
}

/// A case of a `first`, as its table writes it.
#[derive(Debug, Serialize)]
struct Case<'a> {
    when: &'a TagFilterData,
    then: Vec<Listed<'a>>,
}

impl AbilityEffect {
    /// Its effects at the unit the list reached.
    fn list(&self) -> Vec<Listed<'_>> {
        let at = |effect| Listed { effect, to: None };
        let effect = match self {
            Self::Capture => Effect::Capture { team: None },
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
            Self::Unman { team, modifier } => {
                let captured = Effect::Capture { team: Some(team) };
                let held = Effect::Modifier {
                    id: modifier,
                    duration_ms: None,
                };
                return vec![at(captured), at(held)];
            }
            Self::Crew { tag } => {
                let captured = Effect::Capture { team: None };
                return vec![at(captured), at(Effect::Purge { tag })];
            }
            Self::Attack { modifier } => Effect::Attack { modifier },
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
        ActionKeys {
            name: message.and_then(TextId::new),
            range: Some(Ranked::One(RangeField::Range(self.range))),
            windup_ms: ms(self.windup_ms),
            cooldown_ms: ms(u64::from(self.reload_ms)),
            channel,
            when,
            ..ActionKeys::new(Targeting::Unit(self.targets.clone()))
        }
    }

    /// Its table under `[actions]`, of `keys`: a cast's section, and its effect at its target as
    /// it resolves, then the removal of its unit when it is spent, and, while it persists, at each
    /// tick.
    pub(crate) fn table(&self, keys: &ActionKeys) -> TomlTable {
        let mut table = match self.kind {
            AbilityKind::Cast => keys.table(&CastData {}),
            AbilityKind::Use => keys.table(&UseActionData {}),
        };
        let mut list = self.effect.list();
        if self.persists.is_some() {
            table.insert("on_channel_tick".to_owned(), TomlValue::of(&list));
        }
        if self.spending == Spending::Spent {
            list.push(Listed {
                effect: Effect::Remove {},
                to: Some(To::Source),
            });
        }
        table.insert("on_resolve".to_owned(), TomlValue::of(&list));
        table
    }
}
