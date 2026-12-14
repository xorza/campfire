use std::mem;
use std::ops::RangeInclusive;

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::{Tick, Ticks};
use campfire_math::{Num, Rounding, Vec3};
use campfire_names::MatchNames;
use campfire_sim::{SimComponent, StableId};
use campfire_states::{Replication, SentPredicted};
use campfire_units::{Dead, UnitEntity};
use campfire_values::{ActionStart, ModifierId, NameId};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::action_book::ActionBook;
use crate::action_call::{ResolvedCast, StartedOrder};
use crate::action_kind::ActionKind;
use crate::action_slots::ActionSlots;
use crate::action_slots::action_progress::attack_target::{AttackTarget, TargetSource};
use crate::action_slots::action_progress::held_aim::{AimedAt, HeldAim};
use crate::action_slots::action_progress::pre_attack::PreAttack;
use crate::action_slots::action_progress::progress_dues::ProgressDues;
use crate::action_target::ActionTarget;
use crate::attack_aim::AttackAim;
use crate::channel_call::{ChannelStep, CutChannels};
use crate::checked_action::CheckedAction;
use crate::in_progress::{InProgress, OrderPhase};
use crate::rank_values::RankValues;
use crate::slot_aim::SlotAim;

pub(crate) mod attack_target;
pub(crate) mod held_aim;
pub(crate) mod pre_attack;
pub(crate) mod progress_dues;

/// What a unit's actions have under way, beside its slots, whose table it keys on: the action it
/// was ordered or has under way, one at a time; its aim, the unit its attacks aim at, which is
/// its attack target, attacked again each time a weapon is ready, until another order, or, while
/// it walks with no attack target, the unit its turret aims at, of its scan
/// (04-capabilities/combat.md, A turret has its own target), with the slot of the weapon combat
/// chose this tick against it (04-capabilities/combat.md, The chosen weapon is the attack's) and
/// the pre-attack of a weapon at it; and the channels an order, a stop or an interrupt cut,
/// whose `on_interrupt` has yet to run. An attack's or a channel's step changes it alone, so what reads
/// the slots' table visits no unit for it.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionProgress {
    underway: Option<InProgress>,
    aim: Option<HeldAim>,
    interrupted: CutChannels,
}

impl ActionProgress {
    /// The order it holds ordered, not yet checked, whose action in `slots`, as `book` says, is
    /// of `kind`.
    pub fn ordered(
        &self,
        slots: &ActionSlots,
        book: &ActionBook,
        kind: ActionKind,
    ) -> Option<SlotAim> {
        let Some(InProgress::Order {
            aim,
            phase: OrderPhase::Ordered,
        }) = self.in_progress()
        else {
            return None;
        };
        let slot = slots.slot(aim.slot)?;
        let of_kind = book.get(slot.action?)?.kind == kind;
        of_kind.then_some(aim)
    }

    /// Orders the action in `slot` at `target`, in place of any other action not resolved yet;
    /// an action in `slot` that charges is released instead. A channel it cuts makes its unit
    /// due in `dues`.
    pub fn order(&mut self, slot: u8, target: ActionTarget, dues: &mut ProgressDues<'_>) {
        if let Some(InProgress::Charge { aim, released, .. }) = &mut self.underway
            && aim.slot == slot
        {
            *released = true;
            return;
        }
        self.cut();
        self.end_pre_attack();
        self.underway = Some(InProgress::Order {
            aim: SlotAim { slot, target },
            phase: OrderPhase::Ordered,
        });
        dues.push(self);
    }

    pub const fn in_progress(&self) -> Option<InProgress> {
        self.underway
    }

    /// Schedules the ordered cast at the `target` its check kept, `started`: its unit is due in
    /// `dues` as it resolves. Only an order under way is scheduled.
    pub fn schedule(
        &mut self,
        target: ActionTarget,
        started: StartedOrder,
        dues: &mut ProgressDues<'_>,
    ) {
        let Some(InProgress::Order { aim, phase }) = &mut self.underway else {
            panic!("only an order under way is scheduled");
        };
        aim.target = target;
        *phase = OrderPhase::Started(started);
        dues.push(self);
    }

    /// Makes the ordered cast walk in range of its target, which then owns the unit's walk. Only
    /// an order under way approaches.
    pub fn approach(&mut self) {
        let Some(InProgress::Order { phase, .. }) = &mut self.underway else {
            panic!("only an order under way approaches");
        };
        *phase = OrderPhase::Approaching;
    }

    /// Whether an ordered cast walks in range of its target, and so owns the unit's walk.
    pub const fn is_approaching(&self) -> bool {
        matches!(
            self.underway,
            Some(InProgress::Order {
                phase: OrderPhase::Approaching,
                ..
            })
        )
    }

    /// Starts the ordered cast that passed its checks as `checked`, from `position` at `now`, at
    /// the rank it was checked at, which it keeps to its end: a charged action charges until its
    /// most; any other winds up for `windup`, to resolve as it ends. Only an order under way
    /// begins.
    pub fn begin(
        &mut self,
        checked: &CheckedAction<'_>,
        position: Vec3,
        now: Tick,
        windup: Ticks,
        dues: &mut ProgressDues<'_>,
    ) {
        let Some(InProgress::Order { aim, .. }) = self.underway else {
            panic!("only an order under way begins");
        };
        let rank = checked.rank;
        if let Some(most) = checked.values.charge {
            self.underway = Some(InProgress::Charge {
                aim: SlotAim {
                    slot: aim.slot,
                    target: checked.target,
                },
                origin: position,
                since: now,
                full: now.after(most),
                released: false,
                rank,
            });
        } else {
            let start = ActionStart {
                origin: position,
                charge: None,
            };
            let started = StartedOrder {
                resolves_at: now.after(windup),
                start,
                rank,
            };
            self.schedule(checked.target, started, dues);
        }
    }

    /// Releases a charge its order released, or that is full by `now`: it resolves now, with the
    /// share of its most it charged, its unit due now in `dues`; one neither released nor full
    /// charges on. Only a charge under way is released.
    pub fn release(&mut self, now: Tick, dues: &mut ProgressDues<'_>) {
        let Some(InProgress::Charge {
            aim,
            origin,
            since,
            full,
            released,
            rank,
        }) = self.underway
        else {
            panic!("only a charge under way is released");
        };
        if !released && now < full {
            return;
        }
        let ticks = |to: Tick| {
            let held = to.since(since).expect("a charge ends after it starts");
            i64::try_from(held.get()).expect("a span of ticks within the tick limit fits i64")
        };
        let charge = Num::ONE
            .checked_mul_div_int(ticks(now.min(full)), ticks(full), Rounding::NearestEven)
            .expect("a charge's most is a tick at least, and its share at most 1");
        self.underway = Some(InProgress::Order {
            aim,
            phase: OrderPhase::Started(StartedOrder {
                resolves_at: now,
                start: ActionStart {
                    origin,
                    charge: Some(charge),
                },
                rank,
            }),
        });
        dues.push(self);
    }

    /// Cancels a charge under way, which spends nothing.
    pub const fn cancel_charge(&mut self) {
        if let Some(InProgress::Charge { .. }) = self.underway {
            self.underway = None;
        }
    }

    /// Starts an attack with the weapon in `slot` at the attack target, over the ticks of
    /// `windup`, from its start to the tick it resolves in: its unit is due then in `dues`.
    pub fn schedule_attack(
        &mut self,
        slot: u8,
        windup: RangeInclusive<Tick>,
        dues: &mut ProgressDues<'_>,
    ) {
        let target = self.aimed_at().expect("an attack starts at its target");
        let (started, resolves_at) = windup.into_inner();
        assert!(started <= resolves_at, "an attack resolves after it starts");
        self.underway = Some(InProgress::Attack {
            slot,
            target,
            started,
            resolves_at,
        });
        dues.push(self);
    }

    /// Stops what is under way and spends nothing: a cast, started or walking in range, goes back
    /// to its order, which starts it again from its check; an attack starts again from the attack
    /// target when it may.
    pub fn interrupt(&mut self, dues: &mut ProgressDues<'_>) {
        self.cut();
        match &mut self.underway {
            Some(InProgress::Attack { .. } | InProgress::Charge { .. }) => self.underway = None,
            Some(InProgress::Order { phase, .. }) => *phase = OrderPhase::Ordered,
            Some(InProgress::Channel { .. } | InProgress::WindDown { .. }) | None => {}
        }
        dues.push(self);
    }

    /// Ends what is under way, resolved or not; a channel is cut, its unit due in `dues`.
    pub fn end(&mut self, dues: &mut ProgressDues<'_>) {
        self.halt();
        dues.push(self);
    }

    /// Ends what is under way, as `end` does, but makes no unit due.
    fn halt(&mut self) {
        self.cut();
        self.underway = None;
    }

    /// Cuts a channel under way, for its `on_interrupt` to run, its unit due in `dues`: a new
    /// order of the unit does, and so do a stop and an interrupt.
    pub fn cut_channel(&mut self, dues: &mut ProgressDues<'_>) {
        self.cut();
        dues.push(self);
    }

    /// Winds down the channel under way, as an order cuts it in `now`, when its rule winds down:
    /// the channel is cut, for its `on_interrupt`, and its unit takes no order until its
    /// wind-down passed, its unit due in `dues`. Whether the order waits: the channel wound down
    /// now, or winds down already.
    pub fn wind_down(&mut self, now: Tick, dues: &mut ProgressDues<'_>) -> bool {
        match self.underway {
            Some(InProgress::WindDown { .. }) => true,
            Some(InProgress::Channel {
                aim,
                wind_down: Some(wind_down),
                ..
            }) => {
                self.cut();
                self.underway = Some(InProgress::WindDown {
                    slot: aim.slot,
                    until: now.after(wind_down),
                });
                dues.push(self);
                true
            }
            _ => false,
        }
    }

    /// Whether a channel winds down: its unit takes no order until it ends.
    pub const fn winds_down(&self) -> bool {
        matches!(self.underway, Some(InProgress::WindDown { .. }))
    }

    /// The tick a channel's wind-down ends at, while it winds down.
    pub const fn wind_down_until(&self) -> Option<Tick> {
        match self.underway {
            Some(InProgress::WindDown { until, .. }) => Some(until),
            _ => None,
        }
    }

    /// Cuts a channel under way, as `cut_channel` does, but makes no unit due: its call waits
    /// behind one cut before it since the last step, which a second cut must not lose.
    fn cut(&mut self) {
        if let Some(underway @ InProgress::Channel { .. }) = self.underway {
            self.underway = None;
            let free = self.interrupted.iter_mut().find(|cut| cut.is_none());
            *free.expect("at most two channels of a unit are cut between two steps") =
                underway.channel_call();
        }
    }

    /// Whether damage of more than 0 to the unit cuts the channel under way: its rule, as `book`
    /// gives it at the channel's rank, says so.
    pub fn damage_cuts(&self, book: &ActionBook) -> bool {
        let Some(InProgress::Channel { action, rank, .. }) = self.underway else {
            return false;
        };
        let rule = book
            .get(action)
            .and_then(|action| action.values_at(rank)?.channel);
        rule.is_some_and(|rule| rule.damage_interrupts)
    }

    /// Ends the cast under way, due in `now`, as the server resolves it and a client predicts
    /// it: one that `resolved` channels from the next tick, at its action and the rank it
    /// started with, its slot's times spent by `SlotTimes::spend_cast`; one that did not only
    /// stops.
    pub fn complete_cast(
        &mut self,
        now: Tick,
        resolved: Option<&ResolvedCast>,
        dues: &mut ProgressDues<'_>,
    ) {
        self.halt();
        if let Some(resolved) = resolved {
            self.channel(now, resolved);
        }
        dues.push(self);
    }

    /// Channels the cast that `resolved` in `now`, from the next tick, when its action channels
    /// at its rank.
    fn channel(&mut self, now: Tick, resolved: &ResolvedCast) {
        let &ResolvedCast {
            action,
            call,
            rank,
            values,
            ..
        } = resolved;
        let Some(rule) = values.channel else {
            return;
        };
        let from = now.after(Ticks::new(1));
        self.underway = Some(InProgress::Channel {
            aim: call.aim,
            next: from.after(rule.tick),
            ends: rule.duration.map(|duration| from.after(duration)),
            wind_down: rule.wind_down,
            start: call.start,
            action,
            rank,
        });
    }

    /// Runs the channel at `now`: one due ticks, and the next comes its rule's time between ticks
    /// later, as `book` gives it at the action and rank the channel began with, whatever its slot
    /// learned since; one at its end ends whole, and so does a wind-down at its own. What it
    /// gives back are the hooks to run: a cut channel's, since the last step, and a tick's. A
    /// channel its unit is kept from is cut first, by `cut_channel`.
    pub fn step_channel(
        &mut self,
        now: Tick,
        book: &ActionBook,
        dues: &mut ProgressDues<'_>,
    ) -> ChannelStep {
        let step = self.step(now, book);
        dues.push(self);
        step
    }

    /// Runs the channel, as `step_channel` does, but makes no unit due.
    fn step(&mut self, now: Tick, book: &ActionBook) -> ChannelStep {
        let interrupted = mem::take(&mut self.interrupted);
        if let Some(InProgress::WindDown { until, .. }) = self.underway
            && until <= now
        {
            self.underway = None;
        }
        let Some(underway @ InProgress::Channel { next, ends, .. }) = self.underway else {
            return ChannelStep {
                interrupted,
                ticked: None,
            };
        };
        let ticked = (next <= now).then(|| underway.channel_call()).flatten();
        if ends.is_some_and(|ends| ends <= now) {
            self.underway = None;
        } else if let (Some(call), Some(InProgress::Channel { next, .. })) =
            (ticked, self.underway.as_mut())
        {
            let rule = book
                .get(call.action)
                .and_then(|action| action.values_at(call.rank)?.channel);
            *next = next.after(rule.expect("a channel's action channels at its rank").tick);
        }
        ChannelStep {
            interrupted,
            ticked,
        }
    }

    /// Whether an order is under way: one that waits to start, walks in range, winds up or
    /// charges.
    pub const fn has_order(&self) -> bool {
        matches!(
            self.underway,
            Some(InProgress::Order { .. } | InProgress::Charge { .. })
        )
    }

    /// Whether a channel runs or winds down, or one cut waits for its `on_interrupt`.
    pub const fn is_channel_due(&self) -> bool {
        self.interrupted[0].is_some()
            || matches!(
                self.underway,
                Some(InProgress::Channel { .. } | InProgress::WindDown { .. })
            )
    }

    /// Its attack target, with what gave it.
    pub const fn held_target(&self) -> Option<AttackTarget> {
        match self.aim {
            Some(HeldAim {
                at: AimedAt::Attack(target),
                ..
            }) => Some(target),
            Some(HeldAim {
                at: AimedAt::Turret(_),
                ..
            })
            | None => None,
        }
    }

    /// What its attacks aim at by its attack target.
    pub const fn attack_target(&self) -> Option<AttackAim> {
        match self.held_target() {
            Some(target) => Some(target.aim()),
            None => None,
        }
    }

    /// The unit its turret aims at while it walks with no attack target.
    pub const fn turret_target(&self) -> Option<StableId> {
        match self.aim {
            Some(HeldAim {
                at: AimedAt::Turret(unit),
                ..
            }) => Some(unit),
            Some(HeldAim {
                at: AimedAt::Attack(_),
                ..
            })
            | None => None,
        }
    }

    /// What its attacks aim at: its attack target, else its turret target.
    pub const fn aimed_at(&self) -> Option<AttackAim> {
        match &self.aim {
            Some(aim) => Some(aim.aim()),
            None => None,
        }
    }

    /// What gave it its attack target.
    pub const fn target_source(&self) -> Option<TargetSource> {
        match self.held_target() {
            Some(target) => Some(target.source()),
            None => None,
        }
    }

    /// The slot of the weapon its attacks use against the unit they aim at, as combat chose it
    /// this tick; none while no weapon of it may attack the unit.
    pub const fn weapon(&self) -> Option<u8> {
        match self.aim {
            Some(aim) => aim.weapon,
            None => None,
        }
    }

    /// Attacks the unit it aims at with the weapon of `slot`, or with none. A weapon is chosen
    /// only against a unit it aims at.
    pub fn choose_weapon(&mut self, slot: Option<u8>) {
        match (&mut self.aim, slot) {
            (Some(aim), _) => aim.weapon = slot,
            (None, None) => {}
            (None, Some(_)) => panic!("a weapon is chosen against a target"),
        }
    }

    /// Aims its turret at `target` from now on, or at none, its unit due in `dues` while it has
    /// one; another than the current one cancels an attack on it in its windup and spends nothing.
    /// A turret takes a target of its own only while its unit has no attack target, which comes
    /// first; none leaves an attack target as it is.
    pub fn set_turret_target(&mut self, target: Option<StableId>, dues: &mut ProgressDues<'_>) {
        let attacks = matches!(
            self.aim,
            Some(HeldAim {
                at: AimedAt::Attack(_),
                ..
            })
        );
        assert!(
            target.is_none() || !attacks,
            "a turret takes a target of its own while its unit has none"
        );
        if !attacks && target != self.turret_target() {
            self.aim_at(target.map(AimedAt::Turret));
        }
        dues.push(self);
    }

    /// Drops the unit its attacks aim at, its attack target, else its turret target, as it is no
    /// living enemy any more.
    pub fn drop_aimed(&mut self, dues: &mut ProgressDues<'_>) {
        self.aim_at(None);
        dues.push(self);
    }

    /// Aims at `at`, another unit than the one its attacks aimed at, or at none: the choice of
    /// weapon and the pre-attack go with the aim they were of, and an attack on it in its windup
    /// is cancelled.
    fn aim_at(&mut self, at: Option<AimedAt>) {
        self.aim = at.map(HeldAim::at);
        if matches!(self.underway, Some(InProgress::Attack { .. })) {
            self.underway = None;
        }
    }

    /// What the attack in its windup aims at, if one is.
    pub const fn attacking(&self) -> Option<AttackAim> {
        match self.underway {
            Some(InProgress::Attack { target, .. }) => Some(target),
            _ => None,
        }
    }

    /// Attacks `target` from now on, its unit due in `dues` while it has one; another target than
    /// the one its attacks aim at cancels an attack in its windup and spends nothing. A target ends
    /// its turret target, as its own comes first (04-capabilities/combat.md, A turret has its own
    /// target).
    pub fn set_attack_target(&mut self, target: Option<AttackTarget>, dues: &mut ProgressDues<'_>) {
        match (&mut self.aim, target) {
            // The same aim keeps the weapon chosen and the pre-attack at it.
            (Some(aim), Some(target)) if aim.aim() == target.aim() => {
                aim.at = AimedAt::Attack(target);
            }
            (_, Some(target)) => self.aim_at(Some(AimedAt::Attack(target))),
            (Some(aim), None) if matches!(aim.at, AimedAt::Attack(_)) => self.aim_at(None),
            (_, None) => {}
        }
        dues.push(self);
    }

    /// The pre-attack under way or spent, of a weapon at the unit its attacks aim at.
    pub const fn pre_attack(&self) -> Option<PreAttack> {
        match self.aim {
            Some(aim) => aim.pre_attack,
            None => None,
        }
    }

    /// Starts the pre-attack of the weapon of `slot` at the unit its attacks aim at, done at
    /// `done_at`, in place of any other. A pre-attack begins only at a unit it aims at.
    pub const fn begin_pre_attack(&mut self, slot: u8, done_at: Tick) {
        let aim = self.aim.as_mut().expect("a pre-attack is at a target");
        aim.pre_attack = Some(PreAttack {
            slot,
            done_at,
            spent: false,
        });
    }

    /// Marks its pre-attack spent by a start of its weapon.
    pub const fn spend_pre_attack(&mut self) {
        if let Some(HeldAim {
            pre_attack: Some(pre_attack),
            ..
        }) = &mut self.aim
        {
            pre_attack.spent = true;
        }
    }

    /// Ends its pre-attack, as a loss of reach does.
    pub const fn end_pre_attack(&mut self) {
        if let Some(aim) = &mut self.aim {
            aim.pre_attack = None;
        }
    }

    /// Moves what is under way or cut along, as `count` slots join its unit's at `at`.
    pub(crate) fn slots_added(&mut self, at: usize, count: usize) {
        let moved = |slot: &mut u8| {
            if usize::from(*slot) >= at {
                *slot = u8::try_from(usize::from(*slot) + count).expect("a unit's slots fit u8");
            }
        };
        self.each_slot(moved);
    }

    /// Makes what is under way or cut from slot `a` or `b` follow it, as the two swap.
    pub(crate) fn slots_swapped(&mut self, a: u8, b: u8) {
        let follow = |slot: &mut u8| {
            if *slot == a {
                *slot = b;
            } else if *slot == b {
                *slot = a;
            }
        };
        self.each_slot(follow);
    }

    /// Changes by `change` each slot it names: what is under way, the weapon chosen, the
    /// pre-attack and a cut channel.
    fn each_slot(&mut self, change: impl Fn(&mut u8)) {
        if let Some(underway) = &mut self.underway {
            change(underway.slot_mut());
        }
        if let Some(aim) = &mut self.aim {
            if let Some(weapon) = &mut aim.weapon {
                change(weapon);
            }
            if let Some(pre_attack) = &mut aim.pre_attack {
                change(&mut pre_attack.slot);
            }
        }
        for cut in self.interrupted.iter_mut().flatten() {
            change(&mut cut.call.aim.slot);
        }
    }

    /// Ends what is under way from `slot`, a channel cut, its pre-attack and its choice of weapon,
    /// as its slot is filled afresh: an order of the slot ends, as its action is gone, where an
    /// interrupt sends it back to its order; a wind-down runs on, as it is of the slot, whatever
    /// the slot holds.
    pub(crate) fn slot_emptied(&mut self, slot: u8, dues: &mut ProgressDues<'_>) {
        let underway = self.forget_slot(slot);
        if underway.is_some_and(|underway| !matches!(underway, InProgress::WindDown { .. })) {
            self.end(dues);
        }
    }

    /// Drops the pre-attack and the choice of weapon of `slot`, as the cast that just resolved
    /// from it spent the last use of what filled it, and leaves the channel that cast began
    /// under way: the use is a cost of the cast, as its pools are, and its channel runs at the
    /// action and the rank it began with, whatever its slot holds (04-capabilities/actions.md, A
    /// last use empties its slot under its channel).
    pub(crate) fn slot_spent(&mut self, slot: u8) {
        let underway = self.forget_slot(slot);
        debug_assert!(
            underway.is_none_or(|underway| matches!(underway, InProgress::Channel { .. })),
            "a cast that resolved left its channel under way from its slot, or nothing"
        );
    }

    /// Drops the pre-attack and the choice of weapon of `slot`, which holds them no more; what is
    /// under way from it, for its caller to end or leave.
    fn forget_slot(&mut self, slot: u8) -> Option<InProgress> {
        if let Some(aim) = &mut self.aim {
            if aim.weapon == Some(slot) {
                aim.weapon = None;
            }
            if aim.pre_attack.is_some_and(|held| held.slot == slot) {
                aim.pre_attack = None;
            }
        }
        self.underway.filter(|underway| underway.slot() == slot)
    }
}

impl SimComponent for ActionProgress {
    const NAME: &'static str = "actions.progress";
    type Host = UnitEntity;

    // What is under way of a slot its unit does not have, an attack of no weapon or an order of
    // one, has no rules for a cast to follow; a channel's action is its slot's, at a rank its slot
    // holds or passed, or its slot is empty, as its cast spent the last use of what filled it. A
    // place past the world's bound would overflow the distance to another. A death ends what is
    // under way, the attack target and its pre-attack, and no pass of a dead unit's would end
    // them. An ability's target holds a modifier of the match's.
    fn check(&self, world: &World, entity: Entity) -> bool {
        let book = world.resource::<ActionBook>();
        let dead = world.entity(entity).contains::<Dead>();
        let ended = self.underway.is_none() && self.aim.is_none();
        let modifiers = world.resource::<MatchNames>().count::<ModifierId>();
        let held = match self.target_source() {
            Some(TargetSource::Ability { modifier, .. }) => modifier.index() < modifiers,
            _ => true,
        };
        (!dead || ended)
            && held
            && world
                .get::<ActionSlots>(entity)
                .is_some_and(|slots| self.fits(slots, book))
    }
}

impl ActionProgress {
    /// Whether it holds of a unit with `slots`, its actions in `book`, as a restore checks it.
    fn fits(&self, slots: &ActionSlots, book: &ActionBook) -> bool {
        // An attack under way is at one of its action's ranks, and started its windup no later
        // than it resolves, whatever its weapon's windup is now.
        let underway = self.underway.is_none_or(|underway| {
            let slot = slots.slot(underway.slot());
            let action = slot.and_then(|slot| Some((slot.rank?, book.get(slot.action?)?)));
            let attacks = matches!(underway, InProgress::Attack { .. });
            match underway {
                InProgress::Channel {
                    action: id,
                    rank: at,
                    ends,
                    wind_down,
                    ..
                } => {
                    // A learn raises its slot's rank under it, and a rank never falls; a last use
                    // spent empties its slot under it.
                    let held = slot.is_some_and(|slot| {
                        slot.action.is_none()
                            || (slot.action == Some(id) && slot.rank.is_some_and(|rank| rank >= at))
                    });
                    let rule = book
                        .get(id)
                        .and_then(|action| action.values_at(at)?.channel);
                    // A channel ends exactly when its rule has a length, and winds down as it.
                    return held
                        && rule.is_some_and(|rule| {
                            rule.duration.is_some() == ends.is_some() && rule.wind_down == wind_down
                        });
                }
                // A wind-down is of a slot the unit has, whatever its slot holds now.
                InProgress::WindDown { .. } => return slot.is_some(),
                // A charge is at a rank its action charges at, which its slot holds or passed.
                InProgress::Charge {
                    since, full, rank, ..
                } => {
                    let charges = action.is_some_and(|(held, action)| {
                        let values = action.values_at(rank);
                        rank <= held && values.is_some_and(|values| values.charge.is_some())
                    });
                    return charges && since < full;
                }
                _ => {}
            }
            action.is_some_and(|(rank, action)| {
                let started = match underway {
                    InProgress::Attack {
                        started,
                        resolves_at,
                        ..
                    } => started <= resolves_at,
                    _ => true,
                };
                let attack = !attacks || (action.has_rank(rank) && started);
                (action.kind == ActionKind::Attack) == attacks && attack
            })
        });
        // A cut channel of an action with one, at a rank it has, of a slot it has; a second
        // waits only behind a first.
        let [first, second] = self.interrupted;
        let cuts = || self.interrupted.into_iter().flatten();
        let interrupted = (first.is_some() || second.is_none())
            && cuts().all(|cut| {
                let rule = book
                    .get(cut.action)
                    .and_then(|action| action.values_at(cut.rank)?.channel);
                usize::from(cut.call.aim.slot) < slots.len() && rule.is_some()
            });
        let returns = self.target_source().is_none_or(|source| match source {
            TargetSource::Retaliation { from, .. } => from.within_bound(),
            TargetSource::Order
            | TargetSource::Scan
            | TargetSource::Assist { .. }
            | TargetSource::Ability { .. } => true,
        });
        let aimed = self.aim.is_none_or(|aim| aim.aim().within_bound());
        let places = self.underway.is_none_or(InProgress::check)
            && cuts().all(|cut| cut.call.check())
            && returns
            && aimed;
        // A start holds a charge exactly when its action charges at its rank, as `ctx.charge`
        // reads one.
        let charged = |values: Option<&RankValues>, start: ActionStart| {
            values.is_some_and(|values| values.charge.is_some() == start.charge.is_some())
        };
        let started = match self.underway {
            // A started cast is at a rank of its action, which its slot holds or passed.
            Some(InProgress::Order {
                aim,
                phase: OrderPhase::Started(started),
            }) => {
                let slot = slots.slot(aim.slot);
                let held = slot.is_some_and(|slot| slot.rank >= Some(started.rank));
                let action = slot.and_then(|slot| book.get(slot.action?));
                held && charged(
                    action.and_then(|action| action.values_at(started.rank)),
                    started.start,
                )
            }
            Some(InProgress::Channel {
                action,
                rank,
                start,
                ..
            }) => charged(
                book.get(action).and_then(|held| held.values_at(rank)),
                start,
            ),
            _ => true,
        };
        let cut_start = cuts().all(|cut| {
            let values = book
                .get(cut.action)
                .and_then(|action| action.values_at(cut.rank));
            charged(values, cut.call.start)
        });
        // A chosen weapon and a pre-attack are each of a weapon's slot; that they are of one aim,
        // an attack target or a turret's, is the type's.
        let attacks = |slot: u8| {
            let action = slots.slot(slot).and_then(|slot| book.get(slot.action?));
            action.is_some_and(|action| action.kind == ActionKind::Attack)
        };
        let weapon = self.weapon().is_none_or(attacks);
        let pre_attack = self.pre_attack().is_none_or(|held| attacks(held.slot));
        underway && interrupted && places && started && cut_start && weapon && pre_attack
    }
}

impl Replication for ActionProgress {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentPredicted;
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use bevy_ecs::world::World;

    use crate::action_book::ActionBook;
    use crate::action_slots::ActionSlots;
    use crate::action_slots::action_progress::ActionProgress;

    impl ActionProgress {
        /// Whether it holds of a unit with `slots`, its actions in `world`'s book, as a restore
        /// checks it.
        pub fn check_against(&self, slots: &ActionSlots, world: &World) -> bool {
            self.fits(slots, world.resource::<ActionBook>())
        }
    }
}

#[cfg(test)]
mod tests;
