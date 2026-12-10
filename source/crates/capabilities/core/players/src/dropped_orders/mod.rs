use std::slice;

use bevy_ecs::resource::Resource;
use campfire_common::{PlayerSlot, Tick};
use campfire_declarations::{Report, Role};
use campfire_sim::StableId;

/// The orders of one capability that the tick `tick` dropped, each for a cause `C` its capability
/// names, in input order, each for one of its units, or for none when it had no unit to carry it,
/// the drops of one order together: what a host counts, as a client can send anything and a
/// bot's order that no unit takes shows only as a drop (04-capabilities/control.md, Each
/// capability reports the orders it drops). Not state: it empties as each tick checks its
/// orders.
#[derive(Resource, Debug)]
pub struct DroppedOrders<C: Copy + Send + Sync + 'static> {
    tick: Tick,
    entries: Vec<DroppedOrder<C>>,
    /// The order being checked.
    open: Option<OpenOrder>,
}

/// A drop of an order by one of its units, or by none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DroppedOrder<C> {
    pub player_slot: PlayerSlot,
    /// The order's place among its player's orders of its capability in the tick.
    pub number: u32,
    /// None for an order that no unit carries, as one of no unit its player controls, or of a
    /// player's own.
    pub unit: Option<StableId>,
    pub cause: C,
    /// Whether no unit of its order, nor its player, took it.
    pub untaken: bool,
}

/// The order being checked: whose it is, its first drop, and whether a unit or its player took
/// it.
#[derive(Debug, Clone, Copy)]
struct OpenOrder {
    player_slot: PlayerSlot,
    number: u32,
    first: usize,
    taken: bool,
}

impl<C: Copy + Send + Sync + 'static> DroppedOrders<C> {
    /// The tick whose drops it holds.
    pub const fn tick(&self) -> Tick {
        self.tick
    }

    /// Each drop, in input order.
    pub fn iter(&self) -> slice::Iter<'_, DroppedOrder<C>> {
        self.entries.iter()
    }

    /// The first drop of each order that no one took, in input order.
    pub fn untaken(&self) -> impl Iterator<Item = &DroppedOrder<C>> {
        let mut last = None;
        self.entries.iter().filter(move |drop| {
            let order = Some((drop.player_slot, drop.number));
            let first = last != order;
            last = order;
            first && drop.untaken
        })
    }

    /// Starts the record of `tick`, with no drop and no order open.
    pub fn start(&mut self, tick: Tick) {
        debug_assert!(self.open.is_none(), "the last tick closed its last order");
        self.tick = tick;
        self.entries.clear();
    }

    /// Starts the drops of the order `number` of `player_slot`, and closes the order before it.
    pub fn open(&mut self, player_slot: PlayerSlot, number: u32) {
        self.close();
        self.open = Some(OpenOrder {
            player_slot,
            number,
            first: self.entries.len(),
            taken: false,
        });
    }

    /// Records that `unit`, or no unit, drops the open order for `cause`.
    pub fn refuse(&mut self, unit: Option<StableId>, cause: C) {
        let open = self.open.expect("an order is open");
        self.entries.push(DroppedOrder {
            player_slot: open.player_slot,
            number: open.number,
            unit,
            cause,
            untaken: false,
        });
    }

    /// Records that a unit, or the player, took the open order.
    pub const fn take(&mut self) {
        self.open.as_mut().expect("an order is open").taken = true;
    }

    /// Closes the open order, if any: one that no one took marks its drops untaken.
    pub fn close(&mut self) {
        let Some(open) = self.open.take() else {
            return;
        };
        if !open.taken {
            debug_assert!(
                open.first < self.entries.len(),
                "an untaken order has a drop"
            );
            for drop in &mut self.entries[open.first..] {
                drop.untaken = true;
            }
        }
    }
}

impl<C: Copy + Send + Sync + 'static> Default for DroppedOrders<C> {
    fn default() -> Self {
        Self {
            tick: Tick::default(),
            entries: Vec::new(),
            open: None,
        }
    }
}

impl<'a, C: Copy + Send + Sync + 'static> IntoIterator for &'a DroppedOrders<C> {
    type Item = &'a DroppedOrder<C>;
    type IntoIter = slice::Iter<'a, DroppedOrder<C>>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<C: Copy + Send + Sync + 'static> Report for DroppedOrders<C> {
    fn installed(_: &Role) -> Option<Self> {
        Some(Self::default())
    }
}

#[cfg(test)]
mod tests;
