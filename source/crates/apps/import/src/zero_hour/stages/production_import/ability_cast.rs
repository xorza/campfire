use std::collections::BTreeMap;

use campfire_abilities::CastData;
use campfire_actions::{ActionKeys, ActionRange, RangeField, Targeting};
use campfire_codec::{TomlTable, TomlValue};
use campfire_values::{FilterData, Number, Ranked, TagFilterData, TextId};

/// A special ability's cast (capture-hack-and-sabotage.md, A special ability is a cast): of its
/// unit at a unit of `targets`, `range` meters off, that resolves after `windup_ms`, its unpack
/// and its preparation, and is ready again `reload_ms` after, its power's `ReloadTime` of its
/// unit's own timer; and what it does as it resolves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AbilityCast {
    pub(crate) targets: Vec<FilterData>,
    pub(crate) range: ActionRange,
    pub(crate) windup_ms: u64,
    pub(crate) reload_ms: u32,
    pub(crate) effect: AbilityEffect,
}

/// What an ability's cast does as it resolves, of its power's `Enum`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AbilityEffect {
    /// Captures its target for its unit's side (capture-hack-and-sabotage.md, A capture is an
    /// effect).
    Capture,
}

impl AbilityCast {
    /// Its keys, cast while its unit's tags pass `when`, its name `message`.
    pub(crate) fn keys(&self, when: Option<TagFilterData>, message: &str) -> ActionKeys {
        let ms = |ms| (ms > 0).then(|| Ranked::One(Number::from(ms)));
        ActionKeys {
            name: TextId::new(message),
            range: Some(Ranked::One(RangeField::Range(self.range))),
            windup_ms: ms(i64::try_from(self.windup_ms).expect("a windup the import holds")),
            cooldown_ms: ms(i64::from(self.reload_ms)),
            when,
            ..ActionKeys::new(Targeting::Unit(self.targets.clone()))
        }
    }

    /// Its table under `[actions]`, of `keys`: a cast's section and its effect at its target.
    pub(crate) fn table(&self, keys: &ActionKeys) -> TomlTable {
        let effect = match self.effect {
            AbilityEffect::Capture => "capture",
        };
        let on_resolve = [BTreeMap::from([(effect, TomlTable::default())])];
        let mut table = keys.table(&CastData {});
        table.insert("on_resolve".to_owned(), TomlValue::of(&on_resolve));
        table
    }
}
