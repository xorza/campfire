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
        }
        let effect = match &self.effect {
            AbilityEffect::Capture => Effect::Capture {},
            AbilityEffect::Hack {
                modifier,
                duration_ms,
            } => Effect::Modifier {
                id: modifier,
                duration_ms: *duration_ms,
            },
            AbilityEffect::Steal { resource, amount } => Effect::Steal {
                name: resource,
                amount: *amount,
            },
        };
        let list = TomlValue::of(&[effect]);
        let mut table = keys.table(&CastData {});
        if self.persists.is_some() {
            table.insert("on_channel_tick".to_owned(), list.clone());
        }
        table.insert("on_resolve".to_owned(), list);
        table
    }
}
