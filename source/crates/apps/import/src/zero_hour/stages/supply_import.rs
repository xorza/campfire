use std::collections::BTreeMap;
use std::num::{NonZeroU8, NonZeroU32};

use campfire_actions::{
    ActionKeys, ActionKind, ActionRange, ChannelData, ChannelPaysData, RangeField, Targeting,
};
use campfire_codec::TomlTable;
use campfire_common::DeclaredName;
use campfire_math::{Distance, Num};
use campfire_production::{
    CrippleData, DockDrive, DropOffData, EmptyNode, FramePoint, GatherData, GatherDock, NodeData,
    SpawnSpec, SpawnsData,
};
use campfire_values::{Number, Ranked, Scalar};

use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::object_ini::ini_supply::{
    InternetHack, SupplyDock, SupplyGatherer,
};
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::supply_drop_cause::SupplyDropCause;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::production_cx::ProductionCx;
use crate::zero_hour::types::import_names::NamedObject;
use crate::zero_hour::types::imported_type::ImportedType;

/// Zero Hour's supply, of the unit types production visits (09-zero-hour.md, A box is money): each
/// dock a node of money, its boxes' worth; each supply center a drop-off of money; each gatherer
/// that walks a gather of its own numbers; the free units of each producer, its one-shot spawns
/// that walk; and each hacker's hack, by its type too. It gives each dock its `node`, each supply
/// center its `drop_off` and each building that keeps spawns its `spawns`, as additions, and writes
/// what it drops to the losses, as production's context holds both.
#[derive(Debug, Default)]
pub(crate) struct SupplyImport {
    pub(crate) gathers: BTreeMap<DeclaredName, ImportedGather>,
    pub(crate) hacks: BTreeMap<DeclaredName, ActionKeys>,
    pub(crate) hackers: BTreeMap<DeclaredName, DeclaredName>,
}

/// A gather as the mode's data writes it, `[actions.<id>]`: the pipeline's keys it gives, and its
/// kind's section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ImportedGather {
    keys: ActionKeys,
    gather: GatherData,
}

/// How a spawner sends its kept spawns: each out of its exit, or as their leader, which buds each
/// later one from the nearest (04-capabilities/production.md, A later spawn buds from the nearest
/// spawn).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Spawning {
    ByExit,
    Led,
}

/// How near a builder comes to its building's box, and a gatherer to its dock's, 10 m, the
/// pathfinder's cell: the dozer docks in the free cell beside the building nearest it
/// (09-zero-hour.md, Every command set's trains and builds are imported; 09-zero-hour.md, A
/// gatherer docks as a dozer builds).
pub(crate) const DOCK_RANGE: Num = Num::int(10);

impl SupplyImport {
    /// The gather of `object`, a unit type of `cx`'s names, when it is a gatherer that walks, by
    /// the box value of its rules: its action's name, which goes in its command slots. An AI module
    /// of no box, as a Helix's `ChinookAIUpdate`, gathers nothing in the original either, so it is
    /// no gatherer.
    pub(crate) fn gather<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        object: &'r IniObject,
    ) -> Option<DeclaredName> {
        let rules = cx.rules;
        let gatherer = object.supply().gatherer?;
        let boxes = u32::try_from(gatherer.max_boxes)
            .ok()
            .and_then(NonZeroU32::new)?;
        let typed = cx.names.unit_type(object, rules).ok()?;
        if !typed.imported.walks() {
            cx.stores
                .losses
                .drop(Dropped::of(&object.name, SupplyDropCause::NoWalker));
            return None;
        }
        let imported = match Self::imported(gatherer, boxes, rules) {
            Ok(imported) => imported,
            Err(cause) => {
                cx.stores.losses.drop(Dropped::of(&object.name, cause));
                return None;
            }
        };
        let id = typed.name.id(ActionKind::Gather.name());
        let Ok(id) = id else {
            cx.stores
                .losses
                .drop(Dropped::of(&object.name, SupplyDropCause::LongName));
            return None;
        };
        self.gathers.entry(id.clone()).or_insert(imported);
        Some(id)
    }

    /// The hack of `object`, a unit type of `cx`'s names, when it is a hacker that walks: its
    /// action's name, which goes in its command slots and its hack button makes; its parts the
    /// engine does not hold are dropped (04-capabilities/actions.md, A channel with no end).
    pub(crate) fn hack<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        object: &'r IniObject,
    ) -> Option<DeclaredName> {
        let rules = cx.rules;
        let hacker = object.supply().hacker?;
        let typed = cx.names.unit_type(object, rules).ok()?;
        if !typed.imported.walks() {
            cx.stores
                .losses
                .drop(Dropped::of(&object.name, SupplyDropCause::NoWalker));
            return None;
        }
        let keys = match Self::hacking(hacker, rules) {
            Ok(keys) => keys,
            Err(cause) => {
                cx.stores.losses.drop(Dropped::of(&object.name, cause));
                return None;
            }
        };
        let Ok(id) = typed.name.id("hack") else {
            cx.stores
                .losses
                .drop(Dropped::of(&object.name, SupplyDropCause::LongName));
            return None;
        };
        let cash = Self::cash(hacker.cash);
        let lost = [
            (
                cash.iter().any(|&amount| amount != cash[0]),
                SupplyDropCause::HackVeterancy,
            ),
            (hacker.xp_per_cash > 0, SupplyDropCause::HackExperience),
            (
                game_time::of_ms(hacker.cash_delay_fast_ms).ok()
                    != game_time::of_ms(hacker.cash_delay_ms).ok(),
                SupplyDropCause::HackInBuilding,
            ),
            (
                hacker.variation != 0.0 && hacker.pack_ms > 0,
                SupplyDropCause::PackSpread,
            ),
        ];
        for (_, cause) in lost.into_iter().filter(|(lost, _)| *lost) {
            cx.stores.losses.drop(Dropped::of(&object.name, cause));
        }
        self.hacks.entry(id.clone()).or_insert(keys);
        (self.hackers).insert(typed.name.declared().clone(), id.clone());
        Some(id)
    }

    /// The gather of the type `name`, when it is a gatherer.
    pub(crate) fn gather_of(&self, name: &TypeName) -> Option<&ImportedGather> {
        self.gathers.get(&name.id(ActionKind::Gather.name()).ok()?)
    }

    /// The node of `dock`, of money: its boxes' worth at the box value of `rules` each, which stays
    /// unless it goes as its last box goes, crippled at its really damaged share for one that
    /// `crippled`, as `SupplyWarehouseCripplingBehavior` cripples its dock at `BODY_REALLYDAMAGED`,
    /// killing each docker of no airborne locomotor (04-capabilities/production.md, A node may be
    /// crippled); a cause for a dock of no box, of more money than a node holds, or of a share past
    /// the whole.
    fn node(
        dock: SupplyDock,
        crippled: bool,
        rules: &ZeroHourRules,
    ) -> Result<NodeData, SupplyDropCause> {
        let boxes = u32::try_from(dock.boxes)
            .ok()
            .and_then(NonZeroU32::new)
            .ok_or(SupplyDropCause::NoBoxes)?;
        let amount = boxes
            .checked_mul(rules.game_data.box_value)
            .ok_or(SupplyDropCause::BadNumber)?;
        let cripple = if crippled {
            let below = game_float::to_share(rules.game_data.really_damaged_threshold);
            Some(CrippleData {
                below: below.ok_or(SupplyDropCause::BadNumber)?,
                kills: rules.names.crippled_docker.clone(),
            })
        } else {
            None
        };
        Ok(NodeData {
            resource: rules.names.money.clone(),
            amount,
            empty: if dock.delete_when_empty {
                EmptyNode::Goes
            } else {
                EmptyNode::Stays
            },
            dock: None,
            waiting: Vec::new(),
            cripple,
        })
    }

    /// The gather of `gatherer`: of money, a box of the box value of `rules` at each windup of its
    /// warehouse delay, up to its `boxes`, within the dock range of a dock, standing its center
    /// delay at a drop-off, looking within its scan distance for another dock, aimed at every unit,
    /// as the docks stand on the neutral team and the node book picks the docks among them
    /// (09-zero-hour.md, A gatherer docks as a dozer builds), and of the supply bonus for a
    /// gatherer of a boost, which its upgrade's entry gives (04-capabilities/production.md, A
    /// gatherer's delivery may take a bonus), regrouping at its player's cash generator, command
    /// center or structure (04-capabilities/production.md, A gatherer with nowhere to go regroups);
    /// a cause for a number past what the engine holds.
    fn imported(
        gatherer: SupplyGatherer,
        boxes: NonZeroU32,
        rules: &ZeroHourRules,
    ) -> Result<ImportedGather, SupplyDropCause> {
        let take = boxes
            .checked_mul(rules.game_data.box_value)
            .ok_or(SupplyDropCause::BadNumber)?;
        let ms = |ms| game_time::of_ms(ms).map_err(|_| SupplyDropCause::BadNumber);
        let windup_ms = i64::try_from(ms(gatherer.warehouse_delay_ms)?)
            .map_err(|_| SupplyDropCause::BadNumber)?;
        let bounce = game_float::to_num(gatherer.scan_distance)
            .ok()
            .and_then(Distance::new)
            .ok_or(SupplyDropCause::BadNumber)?;
        let filter = rules.names.every.clone();
        let keys = ActionKeys {
            windup_ms: Some(Ranked::One(Number::from(windup_ms))),
            range: Some(Ranked::One(RangeField::Range(ActionRange::meters(
                DOCK_RANGE,
            )))),
            ..ActionKeys::new(Targeting::Unit(vec![filter]))
        };
        let gather = GatherData {
            resource: rules.names.money.clone(),
            take,
            unit: Some(rules.game_data.box_value),
            bounce: Some(bounce),
            deliver_ms: Some(ms(gatherer.center_delay_ms)?),
            bonus: gatherer.boost().map(|_| rules.names.supply_bonus.clone()),
            regroup: rules.names.regroup.to_vec(),
        };
        Ok(ImportedGather { keys, gather })
    }

    /// The keys of the hack of `hacker`, a cast of no target: its unpack, spread by its variation
    /// each way, then a channel of no end that pays its regular cash of money at each cash
    /// update, and an order's wait of its pack (`HackInternetState::update`); a cause for a time
    /// below 0 or past what the engine holds, a cash below 0, or a variation of 1 or more.
    fn hacking(hacker: InternetHack, rules: &ZeroHourRules) -> Result<ActionKeys, SupplyDropCause> {
        let ms = |ms| {
            game_time::of_ms(ms)
                .ok()
                .and_then(|ms| i64::try_from(ms).ok())
                .ok_or(SupplyDropCause::BadNumber)
        };
        let some_ms = |ms: i64| (ms > 0).then(|| Ranked::One(Number::from(ms)));
        if hacker.cash.iter().any(|&amount| amount < 0) {
            return Err(SupplyDropCause::BadNumber);
        }
        let spread = game_float::to_num(hacker.variation)
            .ok()
            .filter(|spread| (Num::ZERO..Num::ONE).contains(spread))
            .ok_or(SupplyDropCause::BadNumber)?;
        let tick_ms = some_ms(ms(hacker.cash_delay_ms)?).ok_or(SupplyDropCause::BadNumber)?;
        let channel = ChannelData {
            duration_ms: None,
            tick_ms,
            damage_interrupts: false,
            windup_spread: (spread > Num::ZERO)
                .then_some(Ranked::One(Number::Value(Scalar::Decimal(spread)))),
            wind_down_ms: some_ms(ms(hacker.pack_ms)?),
            pays: Some(ChannelPaysData {
                resource: rules.names.money.clone(),
                track: None,
                amount: vec![Self::cash(hacker.cash)[0]],
            }),
        };
        Ok(ActionKeys {
            windup_ms: some_ms(ms(hacker.unpack_ms)?),
            channel: Some(channel),
            ..ActionKeys::new(Targeting::None)
        })
    }

    /// The cash a hack pays at each veterancy from regular, none below 0: the cash of its level
    /// or, where that is 0, of the nearest level below it that is not, else 1, as
    /// `HackInternetState::update` falls through its levels.
    fn cash(cash: [i32; 4]) -> [u32; 4] {
        let mut paid = [1; 4];
        let mut below = 1;
        for (level, &amount) in cash.iter().enumerate() {
            if let Ok(amount) = u32::try_from(amount)
                && amount > 0
            {
                below = amount;
            }
            paid[level] = below;
        }
        paid
    }
}

/// The points of a dock's model, in its frame: where a gatherer docks, its `DockAction`, none to
/// dock at its body (04-capabilities/production.md, A dock has its point), its drive, its
/// `DockStart` and `DockEnd`, and where its waiting gatherers stand, its `DockWaiting` bones in
/// order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct DockPoints {
    pub(crate) at: Option<FramePoint>,
    pub(crate) drive: Option<DockDrive>,
    pub(crate) waiting: Vec<FramePoint>,
}

/// Gives `producer` its node when it is a dock, and its drop-off when it is a supply center,
/// by the box value of `cx`'s rules, each docked at `points`' dock; a node also takes as many of
/// its waiting places as its `NumberApproachPositions` names, none for −1, a dock any number
/// approach (04-capabilities/production.md, A node's workers wait at its places).
pub(crate) fn dock(cx: &mut ProductionCx<'_, '_>, producer: &NamedObject<'_>, points: DockPoints) {
    let DockPoints { at, drive, waiting } = points;
    let rules = cx.rules;
    let object = producer.object;
    let supply = object.supply();
    // A dock that passes through drives its gatherers through its start and end, as
    // `AIDockMoveToEntryState` ignores it then (09-zero-hour.md, The import gives a dock's drive).
    let docked = |passes: bool| {
        at.map(|at| GatherDock {
            at,
            drive: drive.filter(|_| passes),
        })
    };
    if let Some(center) = supply.center {
        let money = rules.names.money.clone();
        let drop_off = DropOffData {
            resources: vec![money],
            dock: docked(center.passes),
        };
        cx.stores.additions.type_mut(&producer.name).drop_off = Some(drop_off);
    }
    let Some(supplied) = supply.dock else {
        return;
    };
    match SupplyImport::node(supplied, supply.crippling.is_some(), rules) {
        Ok(node) => {
            let approaches = usize::try_from(supplied.approaches).unwrap_or(0);
            let waiting = waiting.into_iter().take(approaches).collect();
            let node = NodeData {
                dock: docked(supplied.passes),
                waiting,
                ..node
            };
            cx.stores.additions.type_mut(&producer.name).node = Some(node);
        }
        Err(cause) => cx.stores.losses.drop(Dropped::of(&object.name, cause)),
    }
}

/// The units `object`, a building that trains, frees: its one-shot spawns that walk, each
/// typed in `cx`'s names, which production visits in turn.
pub(crate) fn free<'r>(
    cx: &mut ProductionCx<'r, '_>,
    object: &'r IniObject,
) -> Vec<NamedObject<'r>> {
    let rules = cx.rules;
    let mut freed = Vec::new();
    for template in object.supply().one_shots() {
        let Some(spawned) = walker(cx, template) else {
            continue;
        };
        match cx.names.unit_type(spawned, rules) {
            Ok(typed) => freed.push(NamedObject {
                name: typed.name.clone(),
                object: typed.object,
            }),
            Err(_) => cx
                .stores
                .losses
                .drop(Dropped::of(&spawned.name, SupplyDropCause::NoType)),
        }
    }
    freed
}

/// Keeps the spawns of `producer`, a building, which sends them by its exit or at the open ground
/// nearest it (04-capabilities/production.md, A kept spawn needs no production section), or, by
/// `spawning`, their leader: its kept spawn's templates in turn, each a walker typed in `cx`'s
/// names, its number and its replace delay as the import converts a time (09-zero-hour.md, A kept
/// `SpawnBehavior` converts to spawns; 04-capabilities/production.md, Spawns take their types in
/// turn), led when it leads them (09-zero-hour.md, The import converts a mob); the objects of its
/// spawns' types, to join the walk. None for no kept spawn, and its spawn dropped for a number or a
/// delay past what the engine holds, more templates than a spawner takes, or a spawn of no walk or
/// no life.
pub(crate) fn keep<'r>(
    cx: &mut ProductionCx<'r, '_>,
    producer: &NamedObject<'r>,
    spawning: Spawning,
) -> Vec<NamedObject<'r>> {
    let rules = cx.rules;
    let Some(kept) = producer.object.supply().kept() else {
        return Vec::new();
    };
    if kept.templates.len() > SpawnSpec::MOST_TYPES {
        cx.stores
            .losses
            .drop(Dropped::of(&kept.templates[0], SupplyDropCause::BadNumber));
        return Vec::new();
    }
    let mut walkers = Vec::with_capacity(kept.templates.len());
    for template in &kept.templates {
        let Some(spawned) = walker(cx, template) else {
            return Vec::new();
        };
        walkers.push(spawned);
    }
    let count = u8::try_from(kept.number).ok().and_then(NonZeroU8::new);
    let replace_ms = game_time::of_ms(kept.replace_ms).ok();
    let replace_ms = replace_ms.and_then(|ms| u32::try_from(ms).ok());
    let (Some(count), Some(replace_ms)) = (count, replace_ms) else {
        cx.stores
            .losses
            .drop(Dropped::of(&walkers[0].name, SupplyDropCause::BadNumber));
        return Vec::new();
    };
    let mut units: Vec<NamedObject<'r>> = Vec::with_capacity(walkers.len());
    for spawned in walkers {
        let Ok(typed) = cx.names.unit_type(spawned, rules) else {
            cx.stores
                .losses
                .drop(Dropped::of(&spawned.name, SupplyDropCause::NoType));
            return Vec::new();
        };
        if typed.imported.life().is_none() {
            cx.stores
                .losses
                .drop(Dropped::of(&spawned.name, SupplyDropCause::Unliving));
            return Vec::new();
        }
        units.push(NamedObject {
            name: typed.name.clone(),
            object: typed.object,
        });
    }
    let unit_types = units.iter().map(|unit| unit.name.declared().clone());
    let spawns = SpawnsData {
        unit_types: unit_types.collect(),
        count,
        replace_ms,
        led: spawning == Spawning::Led,
    };
    if spawning == Spawning::Led {
        cx.stores.losses.drop(Dropped::of(
            &producer.object.name,
            SupplyDropCause::LedSpawns,
        ));
    }
    cx.stores.additions.type_mut(&producer.name).spawns = Some(spawns);
    units
}

/// Drops each one-shot spawn of `object`, a building of no production, so of no section to list
/// its free units in (09-zero-hour.md, A free unit needs an exit); its kept spawns need none
/// (04-capabilities/production.md, A kept spawn needs no production section).
pub(crate) fn strand(cx: &mut ProductionCx<'_, '_>, object: &IniObject) {
    for template in object.supply().one_shots() {
        if let Some(spawned) = walker(cx, template) {
            cx.stores
                .losses
                .drop(Dropped::of(&spawned.name, SupplyDropCause::NoExit));
        }
    }
}

/// The object `template` of `cx`'s rules, when it gives a unit type that walks; else none, and
/// its spawn dropped.
fn walker<'r>(cx: &mut ProductionCx<'r, '_>, template: &str) -> Option<&'r IniObject> {
    let rules = cx.rules;
    let Some(spawned) = rules.objects.named(template) else {
        cx.stores
            .losses
            .drop(Dropped::of(template, SupplyDropCause::NoObject));
        return None;
    };
    let cause = match ImportedType::of(spawned, rules) {
        Ok(imported) if imported.walks() => return Some(spawned),
        Ok(_) => SupplyDropCause::NoWalker,
        Err(_) => SupplyDropCause::NoType,
    };
    cx.stores.losses.drop(Dropped::of(&spawned.name, cause));
    None
}

impl ImportedGather {
    /// Its table under `[actions]`.
    pub(crate) fn table(&self) -> TomlTable {
        self.keys.table(&self.gather)
    }
}

/// A gather of one box of one money, a near dock and no delay, for another module's tests.
#[cfg(test)]
impl ImportedGather {
    pub(crate) fn of_box() -> Self {
        use crate::zero_hour::format::ini::object_ini::ini_supply::GathererClass;

        let gatherer = SupplyGatherer {
            class: GathererClass::SupplyTruck,
            max_boxes: 1,
            center_delay_ms: 0,
            warehouse_delay_ms: 0,
            scan_distance: 100.0,
            boost: 0,
        };
        let mut rules = ZeroHourRules::default();
        rules.game_data.box_value = NonZeroU32::MIN;
        SupplyImport::imported(gatherer, NonZeroU32::MIN, &rules)
            .expect("a box of one money imports")
    }
}

#[cfg(test)]
mod tests {
    use campfire_values::{FilterData, Share};

    use super::*;
    use crate::zero_hour::format::ini::object_ini::ini_supply::GathererClass;

    #[test]
    fn a_dock_or_a_gatherer_past_what_a_node_or_a_load_holds_is_dropped() {
        // 2³² ÷ 75 boxes are past a node of `u32`; the most just within it holds.
        let mut rules = ZeroHourRules::default();
        rules.game_data.box_value = NonZeroU32::new(75).unwrap();
        let dock = |boxes| SupplyDock {
            boxes,
            delete_when_empty: false,
            approaches: 0,
            passes: true,
        };
        let most = i32::try_from(u32::MAX / 75).unwrap();
        let held = SupplyImport::node(dock(most), false, &rules).unwrap();
        assert_eq!(held.amount.get(), u32::MAX / 75 * 75);
        assert_eq!(held.cripple, None);
        assert_eq!(
            SupplyImport::node(dock(most + 1), false, &rules),
            Err(SupplyDropCause::BadNumber)
        );
        assert_eq!(
            SupplyImport::node(dock(-1), false, &rules),
            Err(SupplyDropCause::NoBoxes)
        );
        // A crippled dock is crippled at the game's really damaged share, its `f32` 0.35 to the
        // nearest billionth, 0.349999994…, and kills a docker but an aircraft; a share past the
        // whole drops it (04-capabilities/production.md, A node may be crippled).
        rules.game_data.really_damaged_threshold = 0.35;
        let crippled = SupplyImport::node(dock(1), true, &rules).unwrap();
        let cripple = CrippleData {
            below: Share::billionths(349_999_994).unwrap(),
            kills: FilterData::parse("all:!aircraft").unwrap(),
        };
        assert_eq!(crippled.cripple, Some(cripple));
        rules.game_data.really_damaged_threshold = 1.5;
        assert_eq!(
            SupplyImport::node(dock(1), true, &rules),
            Err(SupplyDropCause::BadNumber)
        );
        // A load of as many boxes holds as well, and a delay below 0 is no time.
        let gatherer = |delay| SupplyGatherer {
            class: GathererClass::SupplyTruck,
            max_boxes: 1,
            center_delay_ms: delay,
            warehouse_delay_ms: 0,
            scan_distance: 100.0,
            boost: 0,
        };
        let boxes = |count: i32| NonZeroU32::new(count.unsigned_abs()).unwrap();
        let cause = |gatherer, count| SupplyImport::imported(gatherer, count, &rules).err();
        assert_eq!(cause(gatherer(0), boxes(most)), None);
        assert_eq!(
            cause(gatherer(0), boxes(most + 1)),
            Some(SupplyDropCause::BadNumber)
        );
        assert_eq!(
            cause(gatherer(-1), boxes(1)),
            Some(SupplyDropCause::BadNumber)
        );
    }

    #[test]
    fn a_gatherer_of_a_boost_gathers_for_the_supply_bonus() {
        // A worker's boost names its upgrade, so its gather takes the supply bonus; a truck's,
        // whose class names none, and a worker's of no boost take none.
        let rules = ZeroHourRules::default();
        let bonus = |class, boost| {
            let gatherer = SupplyGatherer {
                class,
                max_boxes: 1,
                center_delay_ms: 0,
                warehouse_delay_ms: 0,
                scan_distance: 100.0,
                boost,
            };
            let imported = SupplyImport::imported(gatherer, NonZeroU32::MIN, &rules).unwrap();
            imported.gather.bonus
        };
        let supply_bonus = Some(rules.names.supply_bonus.clone());
        assert_eq!(bonus(GathererClass::Worker, 8), supply_bonus);
        assert_eq!(bonus(GathererClass::Chinook, 60), supply_bonus);
        assert_eq!(bonus(GathererClass::SupplyTruck, 5), None);
        assert_eq!(bonus(GathererClass::Worker, 0), None);
    }
}
