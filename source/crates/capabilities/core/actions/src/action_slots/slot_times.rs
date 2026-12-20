use std::iter::{self, Copied};
use std::slice;

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::{Tick, Ticks};
use campfire_math::Vec3;
use campfire_script::LivingUnit;
use campfire_sim::{SimComponent, StableId};
use campfire_states::{Replication, SentPredicted};
use campfire_visibility::DataKind;

use campfire_units::{Body, PoolCost, PoolPayer, PoolPurse, UnitEntity, UnitSight};
use campfire_values::{ActionId, Rank, Relation, Team, UnitTags};
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use crate::action::Action;
use crate::action_book::ActionBook;
use crate::action_cooldown::{ActionCooldown, PlayerCooling};
use crate::action_slots::caster::Caster;
use crate::action_slots::use_group::UseGroup;
use crate::action_slots::{ActionSlot, ActionSlots};
use crate::checked_action::CheckedAction;
use crate::player_cooldowns::PlayerCooldowns;
use crate::purse::Purse;
use crate::range_fit::RangeFit;
use crate::rank_toggle::RankToggle;
use crate::rank_values::{ChargeRule, RankValues};
use crate::slot_aim::SlotAim;
use crate::targets::Targets;

/// The times of a unit's action slots, one for each slot of its `ActionSlots`, in their order:
/// what only its owner receives of them, where every client that sees the unit receives the
/// slots.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct SlotTimes(Vec<SlotTime>);

/// A slot's times: the first tick it may start again, its charges, for an action with charges
/// once it has a rank, whether its toggle is on, and the tick its cooldown began to wait, while it
/// waits (04-capabilities/actions.md, A cooldown may wait while its action is blocked).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotTime {
    pub ready_at: Tick,
    pub charges: Option<SlotCharges>,
    pub toggle: bool,
    pub waits_from: Option<Tick>,
}

/// A slot's charges: how many it holds, and the tick the next comes back while it holds fewer
/// than its action's most.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotCharges {
    pub count: u8,
    pub next: Tick,
}

/// What `SlotTimes::start` reads besides the times: the match's book of actions, the tick `now`,
/// the unit as a caster, whose tags and motion may block the action, its slots, its player's
/// cooldowns, none for a unit of no player or a match whose actions keep none there, and what its
/// purse affords, the slot and target `aim` names, how the unit regards a team, `relation`, and
/// the living unit of a stable id, `living`; and the rank it reads its action's values at.
#[derive(Debug)]
pub struct ActionCheck<'b, 'a, R, L, P> {
    pub book: &'b ActionBook,
    pub now: Tick,
    pub caster: Caster<'a>,
    pub slots: &'a ActionSlots,
    pub player: Option<&'a PlayerCooldowns>,
    pub purse: Purse<'a, P>,
    pub aim: SlotAim,
    pub rank: CheckRank,
    pub relation: R,
    pub living: L,
}

/// An action a check found ready but for its target: its id, its action, the rank it read and
/// that rank's values.
#[derive(Debug)]
struct ReadyAction<'b> {
    id: ActionId,
    action: &'b Action,
    rank: Rank,
    values: RankValues,
}

/// The rank a check reads an action's values at: its slot's, as a start checks, or the rank a
/// started cast began with, as its resolve checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckRank {
    Slots,
    Started(Rank),
}

impl SlotCharges {
    /// One charge more, up to `max`: a slot that holds its most, even 255, holds it still, and
    /// one that holds more, as a rank's rule may give fewer, holds the most.
    fn gain(&mut self, max: u8) {
        self.count = self.count.saturating_add(1).min(max);
    }
}

impl SlotTime {
    /// Ready at once, with no charges and no toggle on.
    pub(crate) const READY: Self = Self {
        ready_at: Tick::ZERO,
        charges: None,
        toggle: false,
        waits_from: None,
    };

    /// The first tick it may start again, as `now` stands: its ready tick, later by the ticks
    /// its cooldown has waited since it began to, none at a tick before the wait began, as a
    /// client reads a state it received at a tick it predicts behind it.
    pub const fn ready_by(&self, now: Tick) -> Tick {
        match self.waits_from {
            Some(from) => match now.since(from) {
                Some(waited) => self.ready_at.after(waited),
                None => self.ready_at,
            },
            None => self.ready_at,
        }
    }

    /// Puts it on cooldown at `now` until `ready_at`: a wait under way waits from `now` on, as
    /// the ticks it waited before count no more.
    pub(crate) const fn cool_to(&mut self, ready_at: Tick, now: Tick) {
        self.ready_at = ready_at;
        if self.waits_from.is_some() {
            self.waits_from = Some(now);
        }
    }

    /// Its cooldown, waiting while `blocked` at `now` or not: it begins to wait at `now` as it
    /// becomes blocked while cooling, and as the block ends its ready tick moves back by the ticks
    /// it waited. Whether it changed.
    fn wait(&mut self, blocked: bool, now: Tick) -> bool {
        match (blocked, self.waits_from) {
            (true, None) if self.ready_at > now => {
                self.waits_from = Some(now);
                true
            }
            (false, Some(_)) => {
                self.ready_at = self.ready_by(now);
                self.waits_from = None;
                true
            }
            (true, _) | (false, None) => false,
        }
    }

    /// Its charges at `now` under `rule`, its action's at its rank: none without a rule; full at
    /// first; then each charge that came back by `now`, and no more than the most.
    fn charges_at(&self, rule: Option<ChargeRule>, now: Tick) -> Option<SlotCharges> {
        let rule = rule?;
        let max = rule.max.get();
        let Some(mut charges) = self.charges else {
            return Some(SlotCharges {
                count: max,
                next: now,
            });
        };
        charges.count = charges.count.min(max);
        if rule.recharge == Ticks::ZERO {
            charges.count = max;
        }
        while charges.count < max && charges.next <= now {
            charges.count += 1;
            charges.next = charges.next.after(rule.recharge);
        }
        Some(charges)
    }
}

/// Where a start measures the reach of an action from: the unit's place and body, as `targets`
/// measure reach.
#[derive(Debug, Clone, Copy)]
pub struct StartFrom<'a, 'w, 's, S: UnitSight> {
    pub position: Vec3,
    pub body: Option<&'a Body>,
    pub targets: &'a Targets<'w, 's, S>,
}

/// An action its start checked: what passed its checks, and how its target lies against its
/// reach, within it for an action measured from no place.
#[derive(Debug)]
pub struct StartChecked<'b> {
    pub checked: CheckedAction<'b>,
    pub reach: RangeFit,
}

impl SlotTimes {
    /// The start step of every kind of action, which each kind's own system takes at its own
    /// moment (04-capabilities/actions.md, Each kind calls the shared steps): `check`'s checks,
    /// measured from no place, so within reach; none when it fails a check.
    pub fn start<'b>(
        &self,
        check: ActionCheck<
            'b,
            '_,
            impl Fn(Team) -> Relation,
            impl Fn(StableId) -> Option<LivingUnit>,
            impl PoolPurse,
        >,
    ) -> Option<StartChecked<'b>> {
        let checked = self.checked_action(check)?;
        let reach = RangeFit::Within;
        Some(StartChecked { checked, reach })
    }

    /// The start step, as `start` takes it, of an action measured from `from`: its point target
    /// clamped into its range, as its aim clamps, and its reach tested.
    pub fn start_from<'b, S: UnitSight>(
        &self,
        check: ActionCheck<
            'b,
            '_,
            impl Fn(Team) -> Relation,
            impl Fn(StableId) -> Option<LivingUnit>,
            impl PoolPurse,
        >,
        from: StartFrom<'_, '_, '_, S>,
    ) -> Option<StartChecked<'b>> {
        let mut checked = self.checked_action(check)?;
        checked.clamp(from.position, Body::shape_of(from.body), from.targets);
        let reach = checked.reach(from.position, from.body, from.targets);
        Some(StartChecked { checked, reach })
    }

    /// Whether `check`'s slot may start, as `start` finds it, but for its target, which it tests
    /// not: so a bot asks whether a cast at a unit is ready, as Dota 2's `IsFullyCastable` and Zero
    /// Hour's `CommandButton::isReady` ask it of no target.
    pub fn ready_for(
        &self,
        check: &ActionCheck<
            '_,
            '_,
            impl Fn(Team) -> Relation,
            impl Fn(StableId) -> Option<LivingUnit>,
            impl PoolPurse,
        >,
    ) -> bool {
        self.ready_action(check).is_some()
    }

    /// The action that `check`'s aim names, of a unit with `check`'s slots and these times, when it
    /// may go on: it is `ready_action`'s, and its target is a living unit the action's filter
    /// selects, or the action takes none, which drops any target the order named.
    fn checked_action<'b>(
        &self,
        check: ActionCheck<
            'b,
            '_,
            impl Fn(Team) -> Relation,
            impl Fn(StableId) -> Option<LivingUnit>,
            impl PoolPurse,
        >,
    ) -> Option<CheckedAction<'b>> {
        let ReadyAction {
            id,
            action,
            rank,
            values,
        } = self.ready_action(&check)?;
        let living = &check.living;
        let target = action.start_target(check.aim.target, |target| {
            living(target).map(|unit| ((check.relation)(unit.team), unit.tags))
        })?;
        Some(CheckedAction {
            id,
            target,
            action,
            rank,
            values,
        })
    }

    /// The action that `check`'s aim names, when all but its target lets it go on: its caster is
    /// not blocked from it, its slot holds a learned action that is ready and, with charges, holds
    /// one, and the purse affords its cost in each pool and player resource.
    fn ready_action<'b>(
        &self,
        check: &ActionCheck<
            'b,
            '_,
            impl Fn(Team) -> Relation,
            impl Fn(StableId) -> Option<LivingUnit>,
            impl PoolPurse,
        >,
    ) -> Option<ReadyAction<'b>> {
        let (book, now) = (check.book, check.now);
        let (slot, time) = (
            check.slots.slot(check.aim.slot)?,
            self.slot(check.aim.slot)?,
        );
        if check.caster.blocked(Some(slot), book) {
            return None;
        }
        let id = slot.action?;
        let rank = match check.rank {
            CheckRank::Slots => slot.rank?,
            CheckRank::Started(rank) => rank,
        };
        let action = book.get(id)?;
        let values = *action.values_at(rank)?;
        let affords = (check.purse).affords(&values.cost, action.resource_cost(rank));
        let charged =
            values.charges.is_none() || time.charges.is_some_and(|charges| charges.count > 0);
        let cooled = match (action.cooldown, check.player) {
            (ActionCooldown::Player(PlayerCooling { kept, .. }), Some(player)) => {
                now >= player.ready_at(kept)
            }
            (ActionCooldown::Player(_), None) | (ActionCooldown::Unit(_), _) => true,
        };
        if now < time.ready_by(now) || !cooled || !affords || !charged {
            return None;
        }
        Some(ReadyAction {
            id,
            action,
            rank,
            values,
        })
    }

    /// The times of `slots`, each ready at once, with no charges and no toggle on.
    pub fn ready(slots: &ActionSlots) -> Self {
        Self(vec![SlotTime::READY; slots.len()])
    }

    /// The times of `slots` as their unit spawns at `now`: each ready at once, but each whose
    /// action, by `book`, starts cooling, ready its cooldown after `now`
    /// (04-capabilities/actions.md, An action may start cooling).
    pub fn spawned(slots: &ActionSlots, book: &ActionBook, now: Tick) -> Self {
        let mut times = Self::ready(slots);
        times.start_cooling(slots, book, now);
        times
    }

    /// Starts at `now` the cooldown of each slot of `slots` whose action, by `book`, starts
    /// cooling, at the slot's rank, as its unit comes (04-capabilities/actions.md, An action may
    /// start cooling); a slot that waits waits from `now`, as its cooldown begins anew.
    pub(crate) fn start_cooling(&mut self, slots: &ActionSlots, book: &ActionBook, now: Tick) {
        for (held, time) in self.paired_mut(slots) {
            let action = held.action.and_then(|action| book.get(action));
            let Some(action) = action.filter(|action| action.cooldown.starts()) else {
                continue;
            };
            let Some(values) = held.rank.and_then(|rank| action.values_at(rank)) else {
                continue;
            };
            time.cool_to(now.after(values.cooldown), now);
        }
    }

    /// Holds the wait of each slot of `slots` whose action, by `book`, waits while blocked, as
    /// the unit's `tags` block it at `now` or not, `used` its use group
    /// (04-capabilities/actions.md, A cooldown may wait while its action is blocked). Whether a
    /// time changed.
    pub(crate) fn hold_waits(
        &mut self,
        slots: &ActionSlots,
        book: &ActionBook,
        tags: &UnitTags,
        used: Option<&UseGroup>,
        now: Tick,
    ) -> bool {
        let mut changed = false;
        for (held, time) in self.paired_mut(slots) {
            let waits = held.action.and_then(|action| book.get(action));
            if !waits.is_some_and(|action| action.cooldown.waits()) {
                continue;
            }
            let blocked = tags.properties.blocks(UseGroup::group(used, held, book));
            changed |= time.wait(blocked, now);
        }
        changed
    }

    pub fn slot(&self, slot: u8) -> Option<SlotTime> {
        self.0.get(usize::from(slot)).copied()
    }

    pub fn iter(&self) -> Copied<slice::Iter<'_, SlotTime>> {
        self.0.iter().copied()
    }

    /// The time of `slot`, to change: `Cooldowns` writes its ready tick and its charges.
    pub(crate) fn slot_mut(&mut self, slot: u8) -> &mut SlotTime {
        &mut self.0[usize::from(slot)]
    }

    /// Puts `count` slots at `at`, each ready at once, as the slots gain them there.
    pub(crate) fn insert(&mut self, at: usize, count: usize) {
        self.0
            .splice(at..at, iter::repeat_n(SlotTime::READY, count));
    }

    /// Makes `slot` ready at once, with no charges and no toggle on, as a slot an item fills or
    /// leaves.
    pub(crate) fn reset(&mut self, slot: u8) {
        self.0[usize::from(slot)] = SlotTime::READY;
    }

    /// Swaps the times of slots `a` and `b`, as the slots swap.
    pub(crate) fn swap(&mut self, a: u8, b: u8) {
        self.0.swap(usize::from(a), usize::from(b));
    }

    /// Each slot of `slots` with its time: one time for each slot, as `SlotsMut` keeps them.
    fn paired<'a>(
        &'a self,
        slots: &'a ActionSlots,
    ) -> impl Iterator<Item = (ActionSlot, &'a SlotTime)> + 'a {
        debug_assert_eq!(slots.len(), self.0.len(), "a unit's slots each have a time");
        slots.iter().zip(&self.0)
    }

    /// Each slot of `slots` with its time, to change, as `paired` gives them.
    pub(crate) fn paired_mut<'a>(
        &'a mut self,
        slots: &'a ActionSlots,
    ) -> impl Iterator<Item = (ActionSlot, &'a mut SlotTime)> + 'a {
        debug_assert_eq!(slots.len(), self.0.len(), "a unit's slots each have a time");
        slots.iter().zip(&mut self.0)
    }

    /// Gives each slot of `slots` of `action` that holds charges one more, up to the most `book`
    /// gives the action at the slot's rank, its timer kept.
    pub fn add_charge(&mut self, slots: &ActionSlots, action: ActionId, book: &ActionBook) {
        let rules = book.get(action).expect("an action of the match");
        for (held, time) in self.paired_mut(slots) {
            if held.action != Some(action) {
                continue;
            }
            let rule = held.rank.and_then(|rank| rules.values_at(rank)?.charges);
            if let (Some(charges), Some(rule)) = (&mut time.charges, rule) {
                charges.gain(rule.max.get());
            }
        }
    }

    /// The charges each slot of `slots` holds at `now`, as `book` gives its action's rule at its
    /// rank, for each slot whose charges differ from what it holds: a slot learned since, or a
    /// charge that came back.
    pub(crate) fn charges_due<'a>(
        &'a self,
        slots: &'a ActionSlots,
        book: &'a ActionBook,
        now: Tick,
    ) -> impl Iterator<Item = (u8, Option<SlotCharges>)> + 'a {
        let times = self.paired(slots).map(|(_, time)| time);
        slots
            .indexed()
            .zip(times)
            .filter_map(move |((at, slot), time)| {
                let charges = time.charges_at(slot.charge_rule(book), now);
                (charges != time.charges).then_some((at, charges))
            })
    }

    /// The tick the next charge of a slot of `slots` comes back, as `book` gives its action's
    /// rule at its rank: the earliest of the slots that hold fewer than their most; none when
    /// each holds its most, or holds none.
    pub(crate) fn next_charge(&self, slots: &ActionSlots, book: &ActionBook) -> Option<Tick> {
        self.paired(slots)
            .filter_map(|(slot, time)| {
                let (rule, charges) = (slot.charge_rule(book)?, time.charges?);
                (charges.count < rule.max.get()).then_some(charges.next)
            })
            .min()
    }

    /// Sets the charges of `slot`.
    pub(crate) fn set_charges(&mut self, slot: u8, charges: Option<SlotCharges>) {
        self.0[usize::from(slot)].charges = charges;
    }

    /// Turns the toggle of `slot` on.
    pub fn toggle_on(&mut self, slot: u8) {
        self.0[usize::from(slot)].toggle = true;
    }

    /// Turns the toggle of `slot` off.
    pub fn toggle_off(&mut self, slot: u8) {
        self.0[usize::from(slot)].toggle = false;
    }

    /// Pays the cost of each toggle of `slots` that is on and pays as each attack goes off, from
    /// `pools`, as `book` gives it at the slot's rank, in slot order; one that `pools` cannot pay
    /// with `keep` left for the attack's own cost turns off instead, so the attack still strikes.
    pub fn pay_attack_toggles(
        &mut self,
        slots: &ActionSlots,
        book: &ActionBook,
        pools: &mut impl PoolPayer,
        keep: &PoolCost,
    ) {
        for (held, time) in self.paired_mut(slots) {
            if !time.toggle {
                continue;
            }
            let toggle = held
                .values_in(book)
                .and_then(|values| values.toggle.as_ref())
                .expect("a toggle that is on has its rule");
            let RankToggle::Attack(cost) = toggle else {
                continue;
            };
            let both = cost.checked_add(keep);
            if both.is_some_and(|both| pools.affords(&both)) {
                pools.pay(cost);
            } else {
                time.toggle = false;
            }
        }
    }
}

impl<'a> IntoIterator for &'a SlotTimes {
    type Item = SlotTime;
    type IntoIter = Copied<slice::Iter<'a, SlotTime>>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// A snapshot is untrusted, so times past the most slots a unit holds fail to decode.
impl<'de> Deserialize<'de> for SlotTimes {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let times = Vec::<SlotTime>::deserialize(deserializer)?;
        if times.len() > ActionSlots::LIMIT {
            return Err(D::Error::custom("a unit's slots are at most 256"));
        }
        Ok(Self(times))
    }
}

impl SimComponent for SlotTimes {
    const NAME: &'static str = "actions.slot_times";
    type Host = UnitEntity;

    // Times of no slot, or slots with no times, would be read past one or the other. A toggle on
    // of an action with none, or charges past the action's most or of one with none, have no
    // rule to follow.
    fn check(&self, world: &World, entity: Entity) -> bool {
        let Some(slots) = world.get::<ActionSlots>(entity) else {
            return false;
        };
        if slots.len() != self.0.len() {
            return false;
        }
        let book = world.resource::<ActionBook>();
        slots.iter().zip(&self.0).all(|(held, time)| {
            let values = held.values_in(book);
            let toggle = !time.toggle || values.is_some_and(|values| values.toggle.is_some());
            let charges = time.charges.is_none_or(|charges| {
                let rule = values.and_then(|values| values.charges);
                rule.is_some_and(|rule| charges.count <= rule.max.get())
            });
            let waits = time.waits_from.is_none_or(|_| {
                let action = held.action.and_then(|action| book.get(action));
                action.is_some_and(|action| action.cooldown.waits())
            });
            toggle && charges && waits
        })
    }
}

impl Replication for SlotTimes {
    const KIND: DataKind = DataKind::Cooldowns;
    type Sending = SentPredicted;
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::action_slots::slot_times::{SlotCharges, SlotTimes};

    impl SlotTimes {
        /// Sets the charges of `slot`, whatever its action's rule, as a restore may read them.
        pub fn force_charges(&mut self, slot: u8, charges: Option<SlotCharges>) {
            self.set_charges(slot, charges);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wait_begins_only_while_cooling_and_moves_the_ready_tick_back_by_the_ticks_it_waited() {
        // Ready by tick 30, blocked in tick 10: it waits from 10, so in tick 15 it is ready by
        // 35; as the block ends in tick 20, its ready tick moves back by 10, to 40.
        let mut time = SlotTime {
            ready_at: Tick::new(30),
            ..SlotTime::READY
        };
        assert!(!time.wait(false, Tick::new(5)));
        assert!(time.wait(true, Tick::new(10)));
        assert_eq!(time.waits_from, Some(Tick::new(10)));
        assert!(!time.wait(true, Tick::new(12)));
        assert_eq!(time.ready_by(Tick::new(15)), Tick::new(35));
        // Read at a tick before the wait began, as a client behind the state it holds reads it,
        // it waited none: ready by 30, not by 25.
        assert_eq!(time.ready_by(Tick::new(5)), Tick::new(30));
        assert!(time.wait(false, Tick::new(20)));
        let freed = SlotTime {
            ready_at: Tick::new(40),
            ..SlotTime::READY
        };
        assert_eq!(time, freed);
        // Blocked once ready, from tick 40 on, it does not wait.
        assert!(!time.wait(true, Tick::new(40)));
        assert_eq!(time, freed);
    }

    #[test]
    fn a_charge_gained_stops_at_the_most_even_at_255() {
        let mut charges = SlotCharges {
            count: 254,
            next: Tick::ZERO,
        };
        charges.gain(255);
        assert_eq!(charges.count, 255);
        charges.gain(255);
        assert_eq!(charges.count, 255);
        // A count past a most that fell comes down to it.
        charges.gain(3);
        assert_eq!(charges.count, 3);
    }
}
