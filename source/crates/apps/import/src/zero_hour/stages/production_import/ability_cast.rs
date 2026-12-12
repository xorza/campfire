use campfire_abilities::CastData;
use campfire_actions::{ActionKeys, ActionRange, ChannelData, RangeField, Targeting};
use campfire_codec::{TomlTable, TomlValue};
use campfire_common::DeclaredName;
use campfire_values::{FilterData, Number, Ranked, TagFilterData, TextId};
use serde::Serialize;

/// A special ability's cast (capture-hack-and-sabotage.md, A special ability is a cast): of its
/// unit at a unit of `targets`, `range` meters off, that resolves after `windup_ms`, its unpack
/// and its preparation, and is ready again `reload_ms` after, its power's `ReloadTime` of its
/// unit's own timer; what it does as it resolves, and again at each tick of its persistence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AbilityCast {
    pub(crate) targets: Vec<FilterData>,
    pub(crate) range: ActionRange,
    pub(crate) windup_ms: u64,
    pub(crate) reload_ms: u32,
    pub(crate) persists: Option<Persistence>,
    pub(crate) effect: AbilityEffect,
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
    /// The effect of the first of `cases` whose tags it holds, then its unit leaves
    /// (capture-hack-and-sabotage.md, A sabotage is a cast that spends its unit).
    Sabotage(Vec<SabotageCase>),
}

/// A case of a sabotage: its effect at a building whose tags pass `when`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SabotageCase {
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
    #[expect(
        clippy::empty_enum_variants_with_brackets,
        reason = "serde writes a variant of braces as a table, as the effect's data reads it"
    )]
    Capture {},
    Modifier {
        id: &'a DeclaredName,
        duration_ms: u64,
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
    /// Its list, each effect at the unit the list reached but a sabotage's removal of its unit.
    fn list(&self) -> Vec<Listed<'_>> {
        let at = |effect| Listed { effect, to: None };
        let effect = match self {
            Self::Capture => Effect::Capture {},
            Self::Hack {
                modifier,
                duration_ms,
            } => Effect::Modifier {
                id: modifier,
                duration_ms: *duration_ms,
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
            Self::Sabotage(cases) => {
                let cases = cases.iter().map(|case| Case {
                    when: &case.when,
                    then: case.effect.list(),
                });
                let spent = Listed {
                    effect: Effect::Remove {},
                    to: Some(To::Source),
                };
                return vec![at(Effect::First(cases.collect())), spent];
            }
        };
        vec![at(effect)]
    }
}

impl AbilityCast {
    /// Its keys, cast while its unit's tags pass `when`, its name `message`.
    pub(crate) fn keys(&self, when: Option<TagFilterData>, message: &str) -> ActionKeys {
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
            name: TextId::new(message),
            range: Some(Ranked::One(RangeField::Range(self.range))),
            windup_ms: ms(self.windup_ms),
            cooldown_ms: ms(u64::from(self.reload_ms)),
            channel,
            when,
            ..ActionKeys::new(Targeting::Unit(self.targets.clone()))
        }
    }

    /// Its table under `[actions]`, of `keys`: a cast's section, and its effect at its target as
    /// it resolves and, while it persists, at each tick.
    pub(crate) fn table(&self, keys: &ActionKeys) -> TomlTable {
        let list = TomlValue::of(&self.effect.list());
        let mut table = keys.table(&CastData {});
        if self.persists.is_some() {
            table.insert("on_channel_tick".to_owned(), list.clone());
        }
        table.insert("on_resolve".to_owned(), list);
        table
    }
}
