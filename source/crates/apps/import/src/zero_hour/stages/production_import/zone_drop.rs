use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use campfire_actions::{ActionKeys, Targeting};
use campfire_airfields::RunEdge;
use campfire_codec::TomlTable;
use campfire_common::DeclaredName;
use campfire_stats::{IntervalActionData, UpgradeData};
use campfire_values::{FilterData, Number};

use crate::zero_hour::format::ini::object_ini::ini_supply::OverTime;
use crate::zero_hour::loss::power_drop_cause::PowerDropCause;
use crate::zero_hour::loss::supply_drop_cause::SupplyDropCause;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::stages::production_cx::ProductionCx;
use crate::zero_hour::stages::production_import::power_strike::StrikeRun;
use crate::zero_hour::stages::production_import::strike_list::{StrikeAim, StrikeList};
use crate::zero_hour::stages::production_import::{ImportedAction, MadeSection};
use crate::zero_hour::types::import_names::NamedObject;

/// The interval action of a drop zone, which its modifier's interval casts at its unit: its runs,
/// sent at the unit's place, as an `OCLUpdate` of `CreateAtEdge` makes its list from the edge
/// nearest its object at the object (09-zero-hour.md, A drop zone's run is an interval).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ZoneDrop {
    pub(super) runs: Vec<StrikeRun>,
}

/// A drop zone's `OCLUpdate` converted: its interval action and the drop actions of its runs, by
/// their ids, its type's modifier, and the entry that holds it under its name, and what it loses.
#[derive(Debug)]
pub(super) struct ConvertedZone {
    pub(super) actions: BTreeMap<DeclaredName, ImportedAction>,
    pub(super) modifier: ImportedModifier,
    pub(super) entry: UpgradeData,
    pub(super) losses: BTreeSet<PowerDropCause>,
}

/// Why a drop zone's `OCLUpdate` does not convert: a cause of its module, or of its list's
/// delivery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ZoneDropCause {
    Module(SupplyDropCause),
    Delivery(PowerDropCause),
}

impl ZoneDrop {
    /// Its table under `[actions]`: `keys`, an interval action's section, and its runs at the
    /// unit it reached.
    pub(super) fn table(&self, keys: &ActionKeys) -> TomlTable {
        let mut table = keys.table(&IntervalActionData {});
        table.insert("on_resolve".to_owned(), StrikeRun::list(&self.runs));
        table
    }

    /// Converts `over_time`, the `OCLUpdate` at `index` of `zone`'s, a unit type of `cx`'s names,
    /// to a modifier its type holds while it is no site, `deliver_<object>`, or
    /// `deliver<index + 1>_<object>` past the first, whose interval of its `MinDelay` sends its
    /// list's runs from the play area's edge nearest it to its place, as `OCLUpdate::update` makes
    /// its list at `findClosestEdgePoint` of its object once each delay passes, the first a delay
    /// after its construction ends (09-zero-hour.md, A drop zone's run is an interval);
    /// its list's types made, as a strike's are. `ObjectsOverTime` for a module of a faction's
    /// lists or one that waits for a player to take it, or that makes its list at its own place;
    /// `OverTimeSpread` for a `MaxDelay` that is not its `MinDelay`; `BadNumber` for a delay of no
    /// frame; `LongName` for a name past a declared name's bytes; the list's cause for a list a
    /// strike does not convert.
    pub(super) fn convert<'r>(
        cx: &mut ProductionCx<'r, '_>,
        zone: &NamedObject<'r>,
        (index, over_time): (usize, &OverTime),
    ) -> Result<ConvertedZone, ZoneDropCause> {
        let list = over_time.list.as_deref();
        let list = list.filter(|_| {
            over_time.at_edge && !over_time.faction_lists && !over_time.faction_triggered
        });
        let list = list.ok_or(ZoneDropCause::Module(SupplyDropCause::ObjectsOverTime))?;
        let [least_ms, most_ms] = over_time.delay_ms;
        if least_ms != most_ms {
            return Err(ZoneDropCause::Module(SupplyDropCause::OverTimeSpread));
        }
        let delay_ms = game_time::of_duration(least_ms);
        let delay_ms = delay_ms.ok().filter(|&ms| ms > 0);
        let delay_ms = delay_ms.ok_or(ZoneDropCause::Module(SupplyDropCause::BadNumber))?;
        let long = |_| ZoneDropCause::Module(SupplyDropCause::LongName);
        let action = ImportName::latin(list).id("deliver").map_err(long)?;
        let kind = match index {
            0 => "deliver".to_owned(),
            at => format!("deliver{}", at + 1),
        };
        let modifier = ImportName::latin(&zone.object.name).id(&kind);
        let modifier = modifier.map_err(long)?;
        let delivery = ZoneDropCause::Delivery;
        let aim = StrikeAim {
            edge: RunEdge::NearSource,
            open_within: None,
        };
        let planned = StrikeList::plan(cx.rules, list, aim).map_err(delivery)?;
        let made = planned.typed((cx.names, &cx.rules.names), &mut cx.stores.additions);
        let made = made.map_err(delivery)?;
        // A zone's drop lands no area, so its list applies no modifier of its own.
        if !made.modifiers.is_empty() {
            return Err(delivery(PowerDropCause::Bomb));
        }
        let interval = ImportedAction {
            keys: ActionKeys::new(Targeting::Unit(vec![FilterData::all()])),
            made: MadeSection::Zone(Self { runs: made.runs }),
        };
        let mut actions = made.actions;
        actions.insert(action.clone(), interval);
        let delay_ms = i64::try_from(delay_ms).expect("a time of an `Int` of frames");
        Ok(ConvertedZone {
            actions,
            modifier: ImportedModifier {
                interval_ms: Some(Number::from(delay_ms)),
                interval_action: Some(action),
                ..ImportedModifier::default()
            },
            entry: UpgradeData {
                triggers: Vec::new(),
                all: false,
                sources: NonZeroU32::MIN,
                conflicts: Vec::new(),
                when: Some(cx.rules.names.built.clone()),
                below: None,
                stays: false,
                modifier,
            },
            losses: made.losses,
        })
    }
}
