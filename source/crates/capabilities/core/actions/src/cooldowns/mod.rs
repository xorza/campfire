use bevy_ecs::entity::Entity;
use bevy_ecs::world::{EntityMut, World};
use campfire_common::{Tick, Ticks};
use campfire_players::PlayersWorld;
use campfire_units::Owner;
use campfire_values::ActionId;

use crate::action_book::ActionBook;
use crate::action_call::ResolvedCast;
use crate::action_kind::ActionKind;
use crate::action_slots::slot_times::SlotTimes;
use crate::action_slots::{ActionSlot, ActionSlots};
use crate::cut::Cut;
use crate::player_cooldowns::PlayerCooldowns;
use crate::rank_values::ChargeRule;
use crate::slot_kind::SlotKind;

/// The one writer of a unit's cooldowns, and of its player's for an action its player keeps, so
/// no caller chooses whether the player's time follows (04-capabilities/actions.md, A cut reaches
/// the holder of the cooldown).
#[derive(Debug)]
pub struct Cooldowns<'a> {
    times: &'a mut SlotTimes,
    /// The cooldowns of the unit's player; none for a unit of no player, or a match that keeps
    /// none.
    player: Option<&'a mut PlayerCooldowns>,
}

/// What the commit of an action spends of its slot: the slot, the tick `now` it commits at, the
/// first tick it may start again, its action's charge rule at its rank, for a toggle it turns on,
/// the tick it pays its cost each second from, and the action, when its player keeps its
/// cooldown.
#[derive(Debug, Clone, Copy)]
pub struct SlotCommit {
    pub slot: u8,
    pub now: Tick,
    pub ready_at: Tick,
    pub charges: Option<ChargeRule>,
    pub toggle: bool,
    pub player: Option<ActionId>,
}

/// A set of the cooldown of `action` at the tick `now`, to end at `ready_at`, and the action its
/// player keeps it under, when its player keeps it.
#[derive(Debug, Clone, Copy)]
pub struct CooldownSet {
    pub action: ActionId,
    pub player: Option<ActionId>,
    pub now: Tick,
    pub ready_at: Tick,
}

/// The slots a cut or a restart of cooldowns picks: those of one action, those of one kind, or
/// every slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotSelect {
    Action(ActionId),
    Kind(SlotKind),
    All,
}

impl SlotCommit {
    /// The commit of slot `slot` at `now` that puts it on cooldown until `ready_at` alone: no
    /// charge, no toggle, and no player's time.
    pub const fn cooling(slot: u8, now: Tick, ready_at: Tick) -> Self {
        Self {
            slot,
            now,
            ready_at,
            charges: None,
            toggle: false,
            player: None,
        }
    }

    /// What the cast `resolved` commits of its slot as it resolves at `now`: its cooldown and
    /// charge, and its toggle turned on.
    pub const fn cast(resolved: &ResolvedCast, now: Tick) -> Self {
        Self {
            slot: resolved.call.aim.slot,
            now,
            ready_at: now.after(resolved.values.cooldown),
            charges: resolved.values.charges,
            toggle: resolved.values.toggle.is_some(),
            player: resolved.kept,
        }
    }
}

impl SlotSelect {
    fn picks(self, slot: ActionSlot) -> bool {
        match self {
            Self::Action(action) => slot.action == Some(action),
            Self::Kind(kind) => slot.kind == kind,
            Self::All => true,
        }
    }
}

impl<'a> Cooldowns<'a> {
    pub const fn of(times: &'a mut SlotTimes, player: Option<&'a mut PlayerCooldowns>) -> Self {
        Self { times, player }
    }

    /// Runs `change` on the cooldowns of the unit of `entity` and of its owner's player, with the
    /// unit's slots, as an effect or an exclusive system changes them; none for a unit without
    /// slots.
    pub fn with<R>(
        world: &mut World,
        entity: Entity,
        change: impl FnOnce(&ActionSlots, Cooldowns<'_>) -> R,
    ) -> Option<R> {
        let owner = world.get::<Owner>(entity).map(|owner| owner.player_slot());
        let Some(player) = owner.and_then(|owner| world.player_entity(owner)) else {
            let [unit] = world.entity_mut([entity]);
            return Self::with_unit(unit, None, change);
        };
        let [unit, mut player] = world.entity_mut([entity, player]);
        let mut held = player.get_mut::<PlayerCooldowns>();
        Self::with_unit(unit, held.as_deref_mut(), change)
    }

    fn with_unit<R>(
        mut unit: EntityMut<'_>,
        player: Option<&mut PlayerCooldowns>,
        change: impl FnOnce(&ActionSlots, Cooldowns<'_>) -> R,
    ) -> Option<R> {
        let (slots, mut times) = unit
            .get_components_mut::<(&ActionSlots, &mut SlotTimes)>()
            .ok()?;
        Some(change(slots, Cooldowns::of(&mut times, player)))
    }

    /// The commit step's spend of the slot's time, which each kind takes at its own moment, as its
    /// cost goes through `Payer::pay`: its cooldown to `commit.ready_at`, on its player's
    /// cooldowns too for an action its player keeps, and under its charge rule a charge, the
    /// timer of the next starting as the slot falls below its most; and the toggle it turns on.
    pub fn commit(&mut self, commit: SlotCommit) {
        let SlotCommit {
            slot,
            now,
            ready_at,
            charges,
            toggle,
            player: kept,
        } = commit;
        let held = self.times.slot_mut(slot);
        held.cool_to(ready_at, now);
        if let (Some(action), Some(player)) = (kept, &mut self.player) {
            player.cool_down(action, ready_at);
        }
        if let Some(rule) = charges {
            let charges = held
                .charges
                .as_mut()
                .expect("an action with charges filled them");
            if charges.count == rule.max.get() {
                charges.next = now.after(rule.recharge);
            }
            charges.count = charges
                .count
                .checked_sub(1)
                .expect("an action starts only with a charge");
        }
        if toggle {
            held.toggle = true;
        }
    }

    /// Takes `cut` off what is left at `now` of the cooldown of each slot of `slots` that
    /// `select` picks, and of the time to its next charge, to no earlier than `now`; and off the
    /// player's time of each action a picked slot holds, once an action, however many slots hold
    /// it.
    pub fn cut(&mut self, slots: &ActionSlots, select: SlotSelect, cut: Cut, now: Tick) {
        for (held, time) in self.times.paired_mut(slots) {
            if !select.picks(held) {
                continue;
            }
            time.cool_to(cut.of(time.ready_by(now), now), now);
            if let Some(charges) = &mut time.charges {
                charges.next = cut.of(charges.next, now);
            }
        }
        if let Some(player) = &mut self.player {
            let picked = |action| {
                slots
                    .iter()
                    .any(|slot| select.picks(slot) && slot.action == Some(action))
            };
            player.cut(picked, cut, now);
        }
    }

    /// Sets the cooldown of each slot of `slots` that holds the action of `set`, and its player's
    /// of an action it keeps (04-capabilities/actions.md, A script may set a cooldown).
    pub fn set(&mut self, slots: &ActionSlots, set: CooldownSet) {
        let CooldownSet {
            action,
            player: kept,
            now,
            ready_at,
        } = set;
        for (held, time) in self.times.paired_mut(slots) {
            if held.action == Some(action) {
                time.cool_to(ready_at, now);
            }
        }
        if let (Some(kept), Some(player)) = (kept, &mut self.player) {
            player.cool_down(kept, ready_at);
        }
    }

    /// Starts at `now` the cooldown of each slot of `slots` whose action, by `book`, starts
    /// cooling, as its unit comes, as `SlotTimes::start_cooling` does.
    pub fn start(&mut self, slots: &ActionSlots, book: &ActionBook, now: Tick) {
        self.times.start_cooling(slots, book, now);
    }

    /// Starts again at `now` the cooldown of each slot of `slots` that `select` picks whose action
    /// is a cast of a cooldown at the slot's rank, by `book`, on its player's too for an action
    /// its player keeps, as a recharge restarts a building's powers (04-capabilities/actions.md,
    /// A recharge starts each cooldown again); a charge is kept.
    pub fn restart(
        &mut self,
        slots: &ActionSlots,
        book: &ActionBook,
        select: SlotSelect,
        now: Tick,
    ) {
        for (held, time) in self.times.paired_mut(slots) {
            if !select.picks(held) {
                continue;
            }
            let Some(action) = held.action.and_then(|action| book.get(action)) else {
                continue;
            };
            let values = held.rank.and_then(|rank| action.values_at(rank));
            let Some(values) = values.filter(|_| action.kind == ActionKind::Cast) else {
                continue;
            };
            if values.cooldown == Ticks::ZERO {
                continue;
            }
            let ready_at = now.after(values.cooldown);
            time.cool_to(ready_at, now);
            if let (Some(kept), Some(player)) = (action.cooldown.kept(), &mut self.player) {
                player.cool_down(kept, ready_at);
            }
        }
    }
}

#[cfg(test)]
mod tests;
