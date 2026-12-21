use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use campfire_actions::{ActionKeys, ListHook, Targeting};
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
use crate::zero_hour::stages::skirmish_start::FactionStart;
use crate::zero_hour::types::import_names::NamedObject;

/// The interval action of a drop zone, which its modifier's interval casts at its unit: its runs,
/// sent at the unit's place, as an `OCLUpdate` of `CreateAtEdge` makes its list from the edge
/// nearest its object at the object (09-zero-hour.md, A drop zone's run is an interval).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ZoneDrop {
    pub(super) runs: Vec<StrikeRun>,
}

/// A drop zone's `OCLUpdate` converted: the interval actions and the drop actions of its runs, by
/// their ids, its type's entries, each with the modifier it holds, and what its deliveries and
/// its module lose.
#[derive(Debug, Default)]
pub(super) struct ConvertedZone {
    pub(super) actions: BTreeMap<DeclaredName, ImportedAction>,
    pub(super) entries: Vec<ZoneEntry>,
    pub(super) losses: BTreeSet<PowerDropCause>,
    pub(super) module_losses: Vec<SupplyDropCause>,
}

/// An entry of a drop zone's type and the modifier it holds, under the entry's name of it.
#[derive(Debug)]
pub(super) struct ZoneEntry {
    pub(super) entry: UpgradeData,
    pub(super) modifier: ImportedModifier,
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
        ListHook::OnResolve.insert(&mut table, StrikeRun::list(&self.runs));
        table
    }

    /// Converts `over_time`, the `OCLUpdate` at `index` of `zone`'s, a unit type of `cx`'s names,
    /// to a modifier its type holds while it is no site, `deliver_<object>`, or
    /// `deliver<index + 1>_<object>` past the first, whose interval of its `MinDelay` sends its
    /// list's runs from the play area's edge nearest it to its place, as `OCLUpdate::update` makes
    /// its list at `findClosestEdgePoint` of its object once each delay passes, the first a delay
    /// after its construction ends (09-zero-hour.md, A drop zone's run is an interval);
    /// its list's types made, as a strike's are. A module that waits for a player to take it
    /// converts each list of a faction a player plays to such a modifier,
    /// `deliver_<faction>_<object>` or `deliver<index + 1>_<faction>_<object>`, held while its
    /// unit's player holds its faction's modifier, as `OCLUpdate::update` starts its wait as a
    /// player takes it and makes the list of its player's side (09-zero-hour.md, A pad delivers
    /// by its owner's faction); a list of a side no player plays is never made, and converts to
    /// nothing. `ObjectsOverTime` for a module that makes its list at its own place, or of no list;
    /// `OverTimeSpread` for a `MaxDelay` that is not its `MinDelay`; `BadNumber` for a delay of no
    /// frame; `LongName` for a name past a declared name's bytes; the list's cause for a list a
    /// strike does not convert.
    pub(super) fn convert<'r>(
        cx: &mut ProductionCx<'r, '_>,
        zone: &NamedObject<'r>,
        (index, over_time): (usize, &OverTime),
    ) -> Result<ConvertedZone, ZoneDropCause> {
        let objects_over_time = ZoneDropCause::Module(SupplyDropCause::ObjectsOverTime);
        if !over_time.at_edge {
            return Err(objects_over_time);
        }
        let [least_ms, most_ms] = over_time.delay_ms;
        if least_ms != most_ms {
            return Err(ZoneDropCause::Module(SupplyDropCause::OverTimeSpread));
        }
        let delay_ms = game_time::of_duration(least_ms);
        let delay_ms = delay_ms.ok().filter(|&ms| ms > 0);
        let delay_ms = delay_ms.ok_or(ZoneDropCause::Module(SupplyDropCause::BadNumber))?;
        let delay_ms = i64::try_from(delay_ms).expect("a time of an `Int` of frames");
        let kind = match index {
            0 => "deliver".to_owned(),
            at => format!("deliver{}", at + 1),
        };
        let held = |kind: &str| {
            ImportName::latin(&zone.object.name)
                .id(kind)
                .map_err(Self::long)
        };
        let mut converted = ConvertedZone::default();
        if !over_time.faction_triggered {
            let list = over_time.list.as_deref().ok_or(objects_over_time)?;
            let modifier = held(&kind)?;
            converted.add(cx, list, delay_ms, Self::entry(cx, Vec::new(), modifier))?;
            return Ok(converted);
        }
        let templates = &cx.rules.templates;
        for faction_list in &over_time.faction_lists {
            let Some(template) = templates.playing(&faction_list.side) else {
                continue;
            };
            let faction = FactionStart::name_of(template).map_err(Self::long)?;
            let trigger = FactionStart::modifier_of(&faction).map_err(Self::long)?;
            let modifier = held(&format!("{kind}_{faction}"))?;
            let entry = Self::entry(cx, vec![trigger], modifier);
            converted.add(cx, &faction_list.list, delay_ms, entry)?;
        }
        if !converted.entries.is_empty() {
            converted
                .module_losses
                .push(SupplyDropCause::OverTimeCapture);
        }
        Ok(converted)
    }

    /// The entry of a zone's type that holds `modifier` while its unit is built and holds one of
    /// `triggers`, or of none for no trigger.
    fn entry(
        cx: &ProductionCx<'_, '_>,
        triggers: Vec<DeclaredName>,
        modifier: DeclaredName,
    ) -> UpgradeData {
        UpgradeData {
            triggers,
            all: false,
            sources: NonZeroU32::MIN,
            conflicts: Vec::new(),
            when: Some(cx.rules.names.built.clone()),
            below: None,
            stays: false,
            modifier,
        }
    }

    fn long<E>(_: E) -> ZoneDropCause {
        ZoneDropCause::Module(SupplyDropCause::LongName)
    }
}

impl ConvertedZone {
    /// Adds `entry`, whose modifier's interval of `delay_ms` casts the interval action of `list`,
    /// `deliver_<list>`, that sends its runs, the list's types made, as a strike's are; the list's
    /// cause for a list a strike does not convert.
    fn add(
        &mut self,
        cx: &mut ProductionCx<'_, '_>,
        list: &str,
        delay_ms: i64,
        entry: UpgradeData,
    ) -> Result<(), ZoneDropCause> {
        let action = ImportName::latin(list)
            .id("deliver")
            .map_err(ZoneDrop::long)?;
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
            made: MadeSection::Zone(ZoneDrop { runs: made.runs }),
        };
        self.actions.extend(made.actions);
        self.actions.insert(action.clone(), interval);
        self.losses.extend(made.losses);
        self.entries.push(ZoneEntry {
            entry,
            modifier: ImportedModifier {
                interval_ms: Some(Number::from(delay_ms)),
                interval_action: Some(action),
                ..ImportedModifier::default()
            },
        });
        Ok(())
    }
}
