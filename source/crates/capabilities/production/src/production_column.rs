use std::ops::Range;

use bevy_ecs::query::{QueryState, ROQueryItem};
use bevy_ecs::world::{World, WorldId};
use campfire_common::PlayerSlot;
use campfire_declarations::ById;
use campfire_math::Num;
use campfire_players::Player;
use campfire_script::{
    AnyKeptRows, Checked, ColumnRows, IdNames, KeptRows, RowFill, ScriptText, ScriptValue, Unit,
    View, ViewColumn,
};
use campfire_sim::StableId;
use campfire_states::Replication;
use campfire_values::{ActionId, Team, UnitType};

use crate::gatherer::Gatherer;
use crate::holdings::{HeldCount, Holdings};
use crate::node::Node;
use crate::played_starts::PlayedStarts;
use crate::player_power::PlayerPower;
use crate::player_supply::PlayerSupply;
use crate::power_book::PowerBook;
use crate::queued_spec::QueuedSpec;
use crate::site::{Site, SiteProgress};
use crate::start_cost::StartCost;
use crate::supply_book::SupplyBook;
use crate::train_queue::TrainQueue;

/// The parts of a unit production adds to its row of the script view.
pub(crate) type RowReads = (
    Option<&'static Gatherer>,
    Option<&'static Site>,
    Option<&'static SiteProgress>,
    Option<&'static TrainQueue>,
    Option<&'static Node>,
);

/// What production adds to the script view: what each unit carries, builds, trains and holds, a
/// row each; each player's supply and power as the view read the match, which the server counts
/// as each tick ends and the column copies (04-capabilities/production.md, A script reads the
/// supply its player holds), none in a mode that counts none; and what each queued action makes,
/// by which scripts read a queue; how many units of each type each player holds, as the
/// holdings followed them last; and what each unit of a player the mode plays may start, as the
/// tick began.
#[derive(Debug, Default)]
pub struct ProductionColumn {
    rows: KeptRows<ProductionRows>,
    supply: Option<Vec<PlayerSupply>>,
    power: Option<Vec<PlayerPower>>,
    /// How many units of each type each player holds, in the holdings' order.
    held: Vec<HeldCount>,
    players: Option<(WorldId, Counts)>,
    queued: ById<ActionId, QueuedSpec>,
    /// What each unit of a player the mode plays may start whatever its cost, with whether its
    /// player affords it, by unit, then action, rising.
    played: Vec<(StableId, ActionId, StartCost)>,
}

/// Each player's supply and power, of the world the query was made for.
type Counts = QueryState<(
    &'static Player,
    Option<&'static PlayerSupply>,
    Option<&'static PlayerPower>,
)>;

/// A unit's row of the production column: the amount it carries, the share of its site's time
/// its progress reached, none for no site, its queue's run of the read's queued actions, and the
/// amount it holds as a node, none for no node.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ProductionRow {
    load: u32,
    site: Option<Num>,
    queue: Range<u32>,
    node: Option<u32>,
}

/// The rows of one read of the production column, and the queued actions of all, trains and
/// researches, one run for each row.
#[derive(Debug, Default, PartialEq, Eq)]
struct ProductionRows {
    rows: Vec<ProductionRow>,
    queued: Vec<ActionId>,
}

/// A unit's row as it joins, but its queue.
#[derive(Debug, Clone, Copy)]
struct RowOf {
    load: u32,
    site: Option<Num>,
    node: Option<u32>,
}

impl ProductionRows {
    /// Adds `row`, whose unit queued `queue`, first to last.
    fn push(&mut self, row: RowOf, queue: impl IntoIterator<Item = ActionId>) {
        let start = u32::try_from(self.queued.len()).expect("a view's trains fit a u32");
        self.queued.extend(queue);
        let end = u32::try_from(self.queued.len()).expect("a view's trains fit a u32");
        self.rows.push(ProductionRow {
            load: row.load,
            site: row.site,
            queue: start..end,
            node: row.node,
        });
    }

    fn queue(&self, row: usize) -> &[ActionId] {
        let Range { start, end } = self.rows[row].queue;
        &self.queued[start as usize..end as usize]
    }
}

impl ColumnRows for ProductionRows {
    fn clear(&mut self) {
        self.rows.clear();
        self.queued.clear();
    }

    fn push_from(&mut self, from: &Self, rows: Range<usize>) {
        self.rows.reserve(rows.len());
        for at in rows {
            let row = &from.rows[at];
            let joins = RowOf {
                load: row.load,
                site: row.site,
                node: row.node,
            };
            self.push(joins, from.queue(at).iter().copied());
        }
    }

    fn len(&self) -> usize {
        self.rows.len()
    }
}

impl ViewColumn for ProductionColumn {
    fn kept(&self) -> &dyn AnyKeptRows {
        &self.rows
    }

    fn kept_mut(&mut self) -> &mut dyn AnyKeptRows {
        &mut self.rows
    }

    // A row holds its queue by action, which the column's book resolves at each read, so no
    // book's change fills the rows again.
    fn begin(&mut self, world: &World) -> bool {
        self.queued = world.resource::<ById<ActionId, QueuedSpec>>().clone();
        self.read_counts(world);
        self.held.clear();
        self.held
            .extend_from_slice(world.resource::<Holdings>().held());
        self.played.clear();
        if let Some(starts) = world.get_resource::<PlayedStarts>() {
            self.played.extend_from_slice(starts.starts());
        }
        false
    }

    /// None: it reads no team's sight.
    fn hides(&self, _: usize, _: Team) -> bool {
        false
    }
}

impl ProductionColumn {
    /// `unit.load`: the amount `unit` carries, 0 with none, or in a view with no production.
    pub fn load(unit: &Unit) -> Checked<i64> {
        let row = unit.admit(Gatherer::KIND)?;
        let load = unit
            .view()
            .column(|column: &Self| column.rows.now().rows[row].load);
        Ok(i64::from(load.unwrap_or(0)))
    }

    /// `unit.site_progress`: the share of its site's time `unit`'s progress reached, from 0 to 1,
    /// `()` for no site, or in a view with no production.
    pub(crate) fn site_progress(unit: &Unit) -> Checked<ScriptValue> {
        let row = unit.admit(SiteProgress::KIND)?;
        let site = unit
            .view()
            .column(|column: &Self| column.rows.now().rows[row].site);
        Ok(site.flatten().map_or(ScriptValue::UNIT, ScriptValue::of))
    }

    /// `unit.queue`: the unit types of the trains `unit` queued, by name, first the one under way,
    /// a research it queued among them skipped; none for no queue, or in a view with no
    /// production.
    pub(crate) fn queue(unit: &Unit) -> Checked<IdNames<UnitType>> {
        let row = unit.admit(TrainQueue::KIND)?;
        let view = unit.view();
        let queue = view.column(|column: &Self| {
            let queued = column.rows.now().queue(row).iter();
            let trains = queued.filter_map(|&action| column.queued.get(action)?.train());
            trains
                .map(|train| ScriptText::from(view.names().name(train.unit_type)))
                .collect()
        });
        Ok(queue.unwrap_or_default())
    }

    /// `unit.node_amount`: the amount `unit` holds as a node, `()` for no node, or in a view with
    /// no production.
    pub(crate) fn node_amount(unit: &Unit) -> Checked<ScriptValue> {
        let row = unit.admit(Node::KIND)?;
        let node = unit
            .view()
            .column(|column: &Self| column.rows.now().rows[row].node);
        Ok(node.flatten().map_or(ScriptValue::UNIT, |amount| {
            ScriptValue::of(i64::from(amount))
        }))
    }

    /// `player_slot`'s supply as `view` read the match, which the server counted as the tick
    /// before ended, its riders' among it; `None` in a mode with no supply.
    pub(crate) fn supply(view: &View, player_slot: PlayerSlot) -> Option<PlayerSupply> {
        view.column(|column: &Self| {
            let supply = column.supply.as_ref()?;
            Some(supply.get(player_slot.index()).copied().unwrap_or_default())
        })
        .flatten()
    }

    /// `player_slot`'s power as `view` read the match; `None` in a mode that counts none.
    pub(crate) fn power(view: &View, player_slot: PlayerSlot) -> Option<PlayerPower> {
        view.column(|column: &Self| {
            let power = column.power.as_ref()?;
            Some(power.get(player_slot.index()).copied().unwrap_or_default())
        })
        .flatten()
    }

    /// Whether the unit `id` of a player the mode plays may start, as the tick began, the train,
    /// the research or the build of an action in one of its slots that `is` takes, whatever its
    /// cost, and what it costs, `Afforded` when any such start is; none in a view with no
    /// production, and for a unit of a player the mode plays not.
    pub fn may_start(
        view: &View,
        id: StableId,
        mut is: impl FnMut(ActionId) -> bool,
    ) -> Option<StartCost> {
        let found = view.column(|column: &Self| {
            let from = column.played.partition_point(|&(unit, ..)| unit < id);
            (column.played[from..].iter())
                .take_while(|&&(unit, ..)| unit == id)
                .filter(|&&(_, action, _)| is(action))
                .map(|&(.., cost)| cost)
                .min()
        });
        found.flatten()
    }

    /// How many living, complete units of `unit_type` `player_slot` holds, its riders among them,
    /// as the server counted them last when `view` read the match; none in a view with no
    /// production.
    pub(crate) fn unit_count(view: &View, player_slot: PlayerSlot, unit_type: UnitType) -> u32 {
        let count =
            view.column(|column: &Self| HeldCount::of(&column.held, player_slot, unit_type));
        count.unwrap_or(0)
    }

    /// Reads each player's supply and power of `world`, by slot, each in a mode that counts it;
    /// the query of the players made again for another world.
    fn read_counts(&mut self, world: &World) {
        Self::begin_counts(&mut self.supply, world.resource::<SupplyBook>().counts());
        let power = world.get_resource::<PowerBook>();
        Self::begin_counts(&mut self.power, power.is_some_and(|book| book.counts()));
        if self.supply.is_none() && self.power.is_none() {
            return;
        }
        if self
            .players
            .as_ref()
            .is_none_or(|(id, _)| *id != world.id())
        {
            self.players = world.try_query().map(|players| (world.id(), players));
        }
        let Some((_, players)) = &mut self.players else {
            return;
        };
        for (player, supply, power) in players.iter(world) {
            let at = player.player_slot().index();
            if let Some((all, &held)) = self.supply.as_mut().zip(supply) {
                Self::set(all, at, held);
            }
            if let Some((all, &held)) = self.power.as_mut().zip(power) {
                Self::set(all, at, held);
            }
        }
    }

    /// Empties `held` for a read of a mode that counts it, and holds none in one that does not.
    fn begin_counts<C>(held: &mut Option<Vec<C>>, counts: bool) {
        if counts {
            held.get_or_insert_with(Vec::new).clear();
        } else {
            *held = None;
        }
    }

    /// Sets the count at `at` of `counts`, a player's slot, to `held`.
    fn set<C: Copy + Default>(counts: &mut Vec<C>, at: usize, held: C) {
        if counts.len() <= at {
            counts.resize(at + 1, C::default());
        }
        counts[at] = held;
    }

    /// Fills a row of the script view with what the unit carries, its site's progress, its queue,
    /// and what it holds as a node.
    pub(super) fn fill_row(
        (gatherer, site, progress, queue, node): ROQueryItem<'_, '_, RowReads>,
        fill: &mut RowFill<'_, Self>,
    ) {
        let load = gatherer
            .and_then(|gatherer| gatherer.load())
            .map_or(0, |load| load.amount);
        let row = RowOf {
            load,
            site: site
                .zip(progress)
                .map(|(site, progress)| progress.share(site)),
            node: node.map(|node| node.amount()),
        };
        let queue = queue.map_or(&[][..], TrainQueue::entries);
        fill.column
            .rows
            .now_mut()
            .push(row, queue.iter().map(|queued| queued.action));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rows_keep_their_queues_as_they_join_and_are_kept() {
        // The rows queue trains 0 and 1, none, 2, and 3, 4 and 5: runs 0..2, 2..2, 2..3 and 3..6.
        let row = |load| RowOf {
            load,
            site: None,
            node: None,
        };
        let train = |ids: &[u32]| ids.iter().map(|&at| ActionId::new(at)).collect::<Vec<_>>();
        let mut read = ProductionRows::default();
        for (joined, queue) in [
            (row(2), train(&[0, 1])),
            (row(7), train(&[])),
            (row(1), train(&[2])),
            (row(3), train(&[3, 4, 5])),
        ] {
            read.push(joined, queue);
        }
        let runs: Vec<Range<u32>> = read.rows.iter().map(|row| row.queue.clone()).collect();
        assert_eq!(runs, [0..2, 2..2, 2..3, 3..6]);
        assert_eq!(read.queue(3), train(&[3, 4, 5]));
        // Kept whole, the next read holds the same; kept from its third row on, the loads 1 and
        // 3 alone, their queues now runs 0..1 and 1..4.
        let mut next = ProductionRows::default();
        next.push_from(&read, 0..4);
        assert_eq!(next, read);
        next.clear();
        next.push_from(&read, 2..4);
        assert_eq!(next.len(), 2);
        let loads: Vec<u32> = next.rows.iter().map(|row| row.load).collect();
        assert_eq!(loads, [1, 3]);
        assert_eq!(
            (next.rows[1].queue.clone(), next.queue(1)),
            (1..4, &*train(&[3, 4, 5]))
        );
        assert_eq!(next.queue(0), train(&[2]));
    }
}
