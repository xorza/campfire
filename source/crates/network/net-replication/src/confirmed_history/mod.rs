use core::iter::FusedIterator;

use bevy_ecs::component::Component;
use bevy_ecs::error::Result;
use bevy_reflect::Reflect;
use bevy_replicon::prelude::{RepliconTick, RuleFns};
use bevy_replicon::shared::replication::deferred_entity::DeferredEntity;
use bevy_replicon::shared::replication::registry::ctx::{RemoveCtx, WriteCtx};
use bytes::Bytes;
use campfire_net_core::Iter as EntryIter;
use campfire_net_core::NetTick;
use campfire_net_core::TickBuffer;
use campfire_net_core::Ticked;
use tracing::debug;

use crate::confirmed_tick_map::ConfirmedTickMap;
use crate::history_component::HistoryComponent;
use crate::history_state::HistoryState;

/// Stores authoritative component states received from the remote.
///
/// The entries are ordered from oldest to newest. An entry is either an explicit authoritative
/// update or removal received from replication, each kept as sent, an equal one too, or an
/// unchanged anchor when prediction or interpolation has external proof that the authoritative
/// state did not change at a tick: a received state that equals the one before it is no such
/// proof, as an earlier state the server sent may still arrive between them.
///
/// Several messages may map to one tick, as a paused server's sends do, and Replicon applies a
/// pass's messages newest first, so an explicit entry keeps its message's Replicon tick, and a
/// state at its tick replaces it only from a message as new or newer.
///
/// An anchor holds its tick alone: its state is the newest explicit one at or before it, which a
/// binary search finds. A late explicit update inserted before an anchor therefore becomes the
/// anchor's state, and the front entry is always explicit.
///
/// `Changed<ConfirmedHistory<C>>` means an authoritative update or removal arrived. Carrying a
/// value forward to a later tick and pruning old entries change no authoritative state, so they
/// do not mark the component changed.
#[derive(Component, Debug, Reflect)]
pub struct ConfirmedHistory<C> {
    /// The tick of every entry, explicit or an anchor.
    entries: TickBuffer<()>,
    /// The explicit states, each at an entry's tick.
    explicit: TickBuffer<Sent<C>>,
}

/// An explicit state of a [`ConfirmedHistory`], with the Replicon tick of the message that sent it.
#[derive(Debug, Reflect)]
struct Sent<C> {
    message: RepliconTick,
    state: HistoryState<C>,
}

impl<C> Default for ConfirmedHistory<C> {
    fn default() -> Self {
        Self {
            entries: TickBuffer::default(),
            explicit: TickBuffer::default(),
        }
    }
}

impl<C> ConfirmedHistory<C> {
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Iterates the present values from oldest to most recent, one for each entry.
    pub fn iter(&self) -> Iter<'_, C> {
        Iter {
            entries: self.entries.iter(),
            explicit: self.explicit.iter().peekable(),
            current: None,
        }
    }

    /// The number of entries at or before `tick`.
    pub fn count_at_or_before(&self, tick: NetTick) -> usize {
        self.entries.count_at_or_before(tick)
    }

    /// The n-th oldest tick in the history.
    pub fn get_nth_tick(&self, n: usize) -> Option<NetTick> {
        self.entries.tick(n)
    }

    /// The n-th oldest resolved state in the history.
    pub fn get_nth_state(&self, n: usize) -> Option<Ticked<&HistoryState<C>>> {
        let tick = self.entries.tick(n)?;
        Some(Ticked::new(tick, self.get_state_at_or_before(tick)?))
    }

    /// The oldest present value in the history.
    pub fn start_present(&self) -> Option<Ticked<&C>> {
        self.get_nth_present(0)
    }

    /// The most recent present value in the history.
    pub fn newest_present(&self) -> Option<Ticked<&C>> {
        self.get_nth_present(self.len().checked_sub(1)?)
    }

    /// The n-th oldest entry if it is a present value.
    pub fn get_nth_present(&self, n: usize) -> Option<Ticked<&C>> {
        let state = self.get_nth_state(n)?;
        Some(Ticked::new(state.tick, state.value.value()?))
    }

    /// The latest authoritative state at or before `tick`.
    pub fn get_state_at_or_before(&self, tick: NetTick) -> Option<&HistoryState<C>> {
        let index = self.explicit.index_at_or_before(tick)?;
        self.explicit.get(index).map(|sent| &sent.value.state)
    }

    /// The latest authoritative state strictly before `tick`.
    pub fn get_state_before(&self, tick: NetTick) -> Option<&HistoryState<C>> {
        let index = self.explicit.index_before(tick)?;
        self.explicit.get(index).map(|sent| &sent.value.state)
    }

    /// Whether the component was removed at a tick after `after`, through `through`. A removal
    /// is an explicit entry, so only the explicit entries between the two ticks are read.
    pub fn has_removal_between(&self, after: NetTick, through: NetTick) -> bool {
        self.explicit
            .iter()
            .skip(self.explicit.count_at_or_before(after))
            .take_while(|state| state.tick <= through)
            .any(|sent| matches!(sent.value.state, HistoryState::Removed))
    }

    /// The authoritative state exactly at `tick`.
    pub fn get_state_at(&self, tick: NetTick) -> Option<&HistoryState<C>> {
        self.entries.index_at(tick)?;
        self.get_state_at_or_before(tick)
    }

    /// Inserts the authoritative `state` at `tick` as the message of Replicon tick `message`
    /// sent it, explicit, in tick order: it replaces an anchor there, and an explicit entry of a
    /// message no newer, but not one of a newer message.
    pub fn insert(&mut self, tick: NetTick, message: RepliconTick, state: HistoryState<C>) {
        if let Some(index) = self.explicit.index_at(tick)
            && self
                .explicit
                .get(index)
                .is_some_and(|held| held.value.message.is_newer(message))
        {
            return;
        }
        self.entries.insert(tick, ());
        self.explicit.insert(tick, Sent { message, state });
    }

    /// Inserts an anchor at `tick`, replacing an explicit entry there: its state is the one
    /// before, which must exist.
    fn insert_anchor(&mut self, tick: NetTick) {
        debug_assert!(
            self.explicit.index_before(tick).is_some(),
            "an unchanged entry follows a state"
        );
        self.entries.insert(tick, ());
        if let Some(index) = self.explicit.index_at(tick) {
            self.explicit.remove(index);
        }
    }

    /// A history of `value` alone, at `tick`, the state of the confirmation of Replicon tick
    /// `message`: a live value that the history takes over.
    pub fn seed(tick: NetTick, message: RepliconTick, value: C) -> Self {
        let mut history = Self::default();
        history.insert_present(tick, message, value);
        history
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.explicit.clear();
    }

    /// Inserts a present authoritative value, as `insert` does.
    pub fn insert_present(&mut self, tick: NetTick, message: RepliconTick, value: C) {
        self.insert(tick, message, HistoryState::Updated(value));
    }

    /// Inserts an authoritative removal, as `insert` does.
    pub fn insert_removed(&mut self, tick: NetTick, message: RepliconTick) {
        self.insert(tick, message, HistoryState::Removed);
    }

    /// Add an unchanged sample at `tick`.
    ///
    /// Use this when another system has proven that the authoritative component
    /// state did not change at `tick` even though no explicit component update
    /// was received.
    pub fn add_unchanged(&mut self, tick: NetTick) -> bool {
        if self.get_state_at(tick).is_some() || self.get_state_before(tick).is_none() {
            return false;
        }
        self.insert_anchor(tick);
        true
    }

    /// Advance the newest present value to `tick` for interpolation.
    ///
    /// Use this only when `tick` comes from a monotonic completeness signal,
    /// such as the latest completed mutate tick. Consecutive unchanged ticks
    /// are stored as separate anchors so user interpolation systems can
    /// align multiple component histories at the same confirmed tick.
    pub fn push_unchanged(&mut self, tick: NetTick) -> Option<NetTick> {
        let newest = self.newest_present()?.tick;
        if tick <= newest {
            return None;
        }
        self.add_unchanged(tick).then_some(newest)
    }

    /// Clear all states strictly older than `tick`, keeping the state at `tick` as the front
    /// entry. The dropped entries' state moves to the front, so nothing is cloned.
    pub fn clear_until_tick(&mut self, tick: NetTick) {
        let count = self.entries.count_before(tick);
        if count == 0 {
            return;
        }
        self.entries.drain_front(count);
        let explicit_count = self.explicit.count_before(tick);
        let dropped = self
            .explicit
            .drain_front(explicit_count)
            .last()
            .expect("the front entry is explicit");
        if self.explicit.front().is_none_or(|front| front.tick != tick) {
            self.explicit.push_front(tick, dropped.value);
        }
        if self.entries.front().is_none_or(|front| front.tick != tick) {
            self.entries.push_front(tick, ());
        }
    }
}

/// One value a confirmed history takes from a replicated message.
#[derive(Debug)]
pub struct ReceivedValue<'a, C> {
    pub tick: NetTick,
    pub value: &'a C,
    /// Whether the message carried the value whole, as a snapshot, rather than a queued diff
    /// the message made ready.
    pub snapshot: bool,
}

/// The receive path that prediction and interpolation share: the values of a component that
/// Replicon's messages write into its confirmed history, each a write function Replicon calls.
impl<C: HistoryComponent> ConfirmedHistory<C> {
    /// Writes a whole value of `C` into its confirmed history. `before_write` sees the value before
    /// the history records it, so a caller can act on it.
    ///
    /// A message that the entity's confirmed ticks do not map is dropped. An entity without a confirmed
    /// history gets one.
    pub fn receive_whole(
        ctx: &mut WriteCtx<'_>,
        rule_fns: &RuleFns<C>,
        entity: &mut DeferredEntity<'_>,
        message: &mut Bytes,
        before_write: impl FnOnce(&mut DeferredEntity<'_>, ReceivedValue<'_, C>),
    ) -> Result<()> {
        let value: C = rule_fns.deserialize(ctx, message)?;
        let Some(tick) = replicated_message_tick(entity, ctx.message_tick) else {
            debug!(
                message_tick = ?ctx.message_tick,
                component = core::any::type_name::<C>(),
                "dropping a value that no confirmed tick maps"
            );
            return Ok(());
        };
        before_write(
            entity,
            ReceivedValue {
                tick,
                value: &value,
                snapshot: true,
            },
        );
        Self::record(entity, tick, ctx.message_tick, HistoryState::Updated(value));
        Ok(())
    }

    /// Writes a removal of `C` into its confirmed history; the live component goes when the
    /// prediction or the interpolation that reads the history reaches its tick.
    ///
    /// A message that the entity's confirmed ticks do not map is dropped. An entity without a confirmed
    /// history gets one.
    pub fn receive_removal(ctx: &mut RemoveCtx, entity: &mut DeferredEntity<'_>) {
        let Some(tick) = replicated_message_tick(entity, ctx.message_tick) else {
            debug!(
                message_tick = ?ctx.message_tick,
                component = core::any::type_name::<C>(),
                "dropping a removal that no confirmed tick maps"
            );
            return;
        };
        Self::record(entity, tick, ctx.message_tick, HistoryState::Removed);
    }

    /// Records `state` at `tick`, sent by the message of Replicon tick `message`, in the
    /// entity's confirmed history, which goes on if it is not there.
    fn record(
        entity: &mut DeferredEntity<'_>,
        tick: NetTick,
        message: RepliconTick,
        state: HistoryState<C>,
    ) {
        if let Some(mut history) = entity.get_mut::<Self>() {
            history.insert(tick, message, state);
        } else {
            let mut history = Self::default();
            history.insert(tick, message, state);
            entity.insert(history);
        }
    }

    /// Records `value` at `tick`, sent by the message of Replicon tick `message`, in the
    /// entity's confirmed history, or in the one it gets.
    pub(crate) fn write(
        entity: &mut DeferredEntity<'_>,
        new_history: &mut Option<Self>,
        tick: NetTick,
        message: RepliconTick,
        value: C,
    ) {
        if let Some(mut history) = entity.get_mut::<Self>() {
            history.insert_present(tick, message, value);
        } else {
            new_history
                .get_or_insert_with(Self::default)
                .insert_present(tick, message, value);
        }
    }
}

/// The authoritative tick of the replicated message of `message_tick`; one that no confirmed tick
/// maps is counted as a fault of the peer's data.
pub(crate) fn replicated_message_tick(
    entity: &DeferredEntity<'_>,
    message_tick: RepliconTick,
) -> Option<NetTick> {
    entity
        .world()
        .resource::<ConfirmedTickMap>()
        .message_tick(message_tick)
}

impl<'a, C> IntoIterator for &'a ConfirmedHistory<C> {
    type Item = Ticked<&'a C>;
    type IntoIter = Iter<'a, C>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// The present values of a [`ConfirmedHistory`], one for each entry, from oldest to most recent.
#[derive(Debug)]
pub struct Iter<'a, C> {
    entries: EntryIter<'a, ()>,
    explicit: core::iter::Peekable<EntryIter<'a, Sent<C>>>,
    current: Option<&'a HistoryState<C>>,
}

impl<'a, C> Iterator for Iter<'a, C> {
    type Item = Ticked<&'a C>;

    fn next(&mut self) -> Option<Self::Item> {
        for entry in self.entries.by_ref() {
            if let Some(sent) = self.explicit.next_if(|sent| sent.tick == entry.tick) {
                self.current = Some(&sent.value.state);
            }
            if let Some(HistoryState::Updated(value)) = self.current {
                return Some(Ticked::new(entry.tick, value));
            }
        }
        None
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, self.entries.size_hint().1)
    }
}

impl<C> FusedIterator for Iter<'_, C> {}

#[cfg(test)]
mod tests;
