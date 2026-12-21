//! The casts units are ordered: their start in Act, and in Hit their resolve, on a client
//! predicted.

use std::mem;

use bevy_ecs::entity::Entity;
use bevy_ecs::query::QueryData;
use bevy_ecs::query::{Has, Without};
use bevy_ecs::system::{Local, Query, Res, ResMut};
use bevy_ecs::world::{Mut, World};
use campfire_actions::{
    ActionBook, ActionCall, ActionKind, ActionProgress, ActionSlot, ActionSlots, ActionTarget, Aim,
    CastSpends, Caster, CheckRank, CheckedAction, Cooldowns, DueCast, EffectListBook, InProgress,
    ListCall, ListHook, ListsOf, OnResolve, OrderPhase, PlayerCooldowns, ProgressDues,
    ProgressIndexes, RangeFit, ResolveKind, ResolvedCast, SlotAim, SlotCommit, SlotTimes,
    StartChecked, StartFrom, Targets, UseGroup,
};
use campfire_common::{PlayerSlot, Tick, Ticks};
use campfire_declarations::ServerForm;
use campfire_deliveries::{Deliverers, Delivering, Launcher};
use campfire_math::{Num, RngStream, Rounding, Vec3};
use campfire_players::{
    OnMatch, PlayerResources, PlayerRows, PlayerRowsMut, PlayersCall, PlayersWorld,
};
use campfire_script::{
    ActionCast, Answered, CallError, CallStart, CastCall, Ctx, LivingUnit, ScriptBatch, ScriptId,
    ScriptValue, ScriptsWorld, View,
};
use campfire_sim::{
    DueUnit, Keyed, Ordered, Position, SimRng, SimTick, SimWorld, StableId, TickClock,
};
use campfire_stats::{PoolBook, StatsWorld, UnitPools, UnitPoolsReadOnly};
use campfire_units::{
    Body, Casting, Dead, Due, ForcedMove, HostTraps, Life, NotCasting, Owner, PoolPayer, SeenBy,
    UnitSight, UnitsWorld, Walk, WalkGoal, WalkItem,
};
use campfire_values::{
    ActionId, ActionStart, Allegiance, DashDelivery, Motion, Rank, Relation, Relations, Team,
    UnitTags,
};

use crate::Abilities;
use crate::cast_reads::{CastAt, CastReads};
use crate::scripted_casts::{ScriptedCast, ScriptedCasts};

/// A cast ready to run: how its call starts, the caster as the script sees it, and its player
/// if any, whose pool its call draws from, its action and rank, its target as the script sees
/// it, its `on_resolve`, and how it resolves.
#[derive(Debug)]
struct Prepared {
    start: CallStart,
    caster: StableId,
    owner: Option<PlayerSlot>,
    action: ActionId,
    rank: Rank,
    target: ScriptValue,
    on_resolve: Option<ScriptId>,
    resolved: ResolvedCast,
}

/// A cast that passed its checks: its caster, the side it acts for, its action as checked, and its
/// call.
#[derive(Debug)]
struct PassedCast<'a> {
    caster: StableId,
    allegiance: Allegiance,
    checked: CheckedAction<'a>,
    call: ActionCall,
}

/// A caster whose cast is due, keyed by its stable id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CastDue(Keyed);

/// What the collect of the due casts reads of a caster, and its progress, which a cast it may not
/// resolve goes back to its order in.
#[derive(Debug, QueryData)]
#[query_data(mutable, derive(Debug))]
pub(crate) struct DueCaster {
    entity: Entity,
    id: &'static StableId,
    progress: &'static mut ActionProgress,
    slots: &'static ActionSlots,
    tags: Option<&'static UnitTags>,
    forced: Has<ForcedMove>,
    used: Option<&'static UseGroup>,
    life: Option<&'static Life>,
    team: &'static Team,
}

impl Prepared {
    /// The call of `passed` in the tick `now`, at its rank, with its delivery for a dash it starts
    /// when it delivers at once, its target as `view` holds it.
    fn of(view: &View, now: Tick, passed: &PassedCast<'_>) -> Self {
        let &PassedCast {
            caster,
            allegiance,
            ref checked,
            call,
        } = passed;
        let (action, rank) = (checked.id, checked.rank);
        let start = Some(call.start);
        let cast = ActionCast {
            action,
            rank,
            caster,
            allegiance,
            package: checked.action.package,
        };
        Self {
            start: CallStart::cast(
                CastCall {
                    start,
                    dash_delivers: checked.action.delivery.is_none().then_some(DashDelivery {
                        source: caster.into(),
                        action,
                        rank,
                        start,
                    }),
                    payer: allegiance.owner,
                    ..CastCall::of(cast)
                },
                now,
            ),
            caster,
            owner: allegiance.owner,
            action,
            rank,
            target: Abilities::target(view, call.aim.target),
            on_resolve: checked.action.hook(ListHook::OnResolve.hook()),
            resolved: checked.resolved(call),
        }
    }
}

/// The stream a cast's spread windup draws from, once for each unit that starts a cast in a tick.
const WINDUP_STREAM: RngStream = RngStream::new("abilities.windup");

#[derive(Debug)]
pub struct Casts;

impl Casts {
    /// Starts each cast or use a unit was ordered, of the units the index of the orders holds, in
    /// Act: one that passes its checks, its target
    /// within range, starts, or for a charged action starts to charge; one whose target is beyond
    /// range, of a unit that walks, walks in range first, its walk in place of any other, and stops
    /// there to start; any other is dropped, and stops the walk it took. A unit its tags or a
    /// forced move keep from casting, or that lives no more, keeps its order, and stands: a cast
    /// it started or walked in range for goes back to it, and a charge ends, spending nothing. A
    /// charge its order released, or that is full, resolves.
    pub(super) fn start_casts<S: UnitSight>(
        (tick, rng): (Res<'_, SimTick>, Res<'_, SimRng>),
        book: Res<'_, ActionBook>,
        (resources, life): (PlayerRows<'_, '_, PlayerResources>, Res<'_, PoolBook>),
        mut cooldowns: PlayerRowsMut<'_, '_, PlayerCooldowns>,
        targets: Targets<'_, '_, S>,
        mut units: Query<
            '_,
            '_,
            (
                (Entity, &StableId, &Position),
                &Team,
                (&ActionSlots, &mut ActionProgress),
                &mut SlotTimes,
                UnitPoolsReadOnly,
                Option<&Owner>,
                Option<&Body>,
                Option<&UnitTags>,
                Has<ForcedMove>,
                Option<Walk>,
                Option<&UseGroup>,
            ),
            (Without<Dead>, Casting),
        >,
        (mut indexes, mut held): (ProgressIndexes<'_>, Local<'_, Vec<DueUnit>>),
    ) {
        let now = tick.start();
        let life = life.life();
        held.clear();
        indexes.orders(&mut held);
        for &DueUnit { id, entity } in &*held {
            // A dead unit keeps its order, for when it lives again; a gone one left the index as
            // its progress went.
            let Ok(unit) = units.get_mut(entity) else {
                continue;
            };
            let (
                (_, _, &position),
                &team,
                (slots, mut progress),
                mut times,
                pools,
                owner,
                body,
                tags,
                forced,
                mut walk,
                used,
            ) = unit;
            let Some(underway) = progress.in_progress().filter(|_| progress.has_order()) else {
                indexes.forget_order(entity);
                continue;
            };
            let dues = &mut indexes.of(id, entity);
            let underway_slot = slots.slot(underway.slot()).expect("a slot the unit has");
            let reads = CastReads {
                slots,
                caster: Caster::of(tags, Motion::of(forced), used),
                lives: pools.lives(),
                pools: pools.of(life),
                resources: resources.of(owner),
                cooldowns: cooldowns.of(owner),
            };
            let blocked = reads.blocked(Some(underway_slot), &book);
            if let InProgress::Charge { .. } = underway {
                if blocked {
                    progress.interrupt(dues);
                } else {
                    progress.release(now, dues);
                }
                continue;
            }
            let Some(InProgress::Order { aim, phase }) = progress.in_progress() else {
                continue;
            };
            let slot = slots
                .slot(aim.slot)
                .expect("an order of a slot the unit has");
            let approached = phase == OrderPhase::Approaching;
            // An item sold in the tick of its order leaves its slot with no action to start.
            let Some(slot_action) = slot.action else {
                Self::drop_cast(&mut progress, walk.as_mut(), approached, dues);
                continue;
            };
            let action = book
                .get(slot_action)
                .expect("a slot's action is in the book");
            if !matches!(
                action.kind,
                ActionKind::Cast | ActionKind::Use | ActionKind::Enter
            ) {
                continue;
            }
            // A blocked entry stops its rider, which walks on into its container once it begins
            // (04-capabilities/interaction.md, A rider walks on into its container).
            let walks_in = action.kind == ActionKind::Enter;
            if blocked {
                if approached || walks_in {
                    Self::walk(walk.as_mut(), None);
                }
                progress.interrupt(dues);
                continue;
            }
            if let OrderPhase::Started(_) = phase {
                continue;
            }
            let time = times.slot(aim.slot).expect("a slot the unit has");
            if time.toggle {
                if now >= time.ready_by(now) {
                    times.toggle_off(aim.slot);
                    let rank = slot.rank.expect("a slot whose toggle is on is learned");
                    let player = cooldowns.of_mut(owner).map(Mut::into_inner);
                    let ready_at = now.after(action.values(rank).cooldown);
                    Cooldowns::of(&mut times, player).commit(SlotCommit {
                        player: action.cooldown.kept(),
                        ..SlotCommit::cooling(aim.slot, now, ready_at)
                    });
                }
                progress.end(dues);
                continue;
            }
            let relation = |other| targets.relation(team, other);
            let from = StartFrom {
                position: position.get(),
                body,
                targets: &targets,
            };
            let cast = CastAt {
                book: &book,
                now,
                aim,
                rank: CheckRank::Slots,
            };
            let check = reads.check(cast, relation, |id| targets.target_for(team, id));
            let Some(StartChecked { checked, reach }) = times.start_from(check, from) else {
                Self::drop_cast(&mut progress, walk.as_mut(), approached, dues);
                continue;
            };
            if reach != RangeFit::Within {
                let to = checked.walk_to(position.get(), body, reach, &targets);
                // A walk that arrived short of its goal ends its cast, as no path comes nearer
                // (04-capabilities/actions.md, An approach that cannot reach ends). A cast at a
                // unit beyond its range walks into it (04-capabilities/actions.md, A cast walks
                // into its unit).
                match (walk.as_mut(), to) {
                    (Some(walk), Some(to)) if !walk.gives_up(to) => {
                        match (reach, checked.target) {
                            (RangeFit::Far, ActionTarget::Unit(unit)) => walk.to_unit(unit, to),
                            _ => walk.to(Some(to)),
                        }
                        progress.approach();
                    }
                    _ => progress.end(dues),
                }
                continue;
            }
            // A rider that walked to its container walks on into it through its entry's windup,
            // to touch it, so it stands in no other walker's way as it boards
            // (04-capabilities/interaction.md, A rider walks on into its container).
            if approached {
                let walk_in = walks_in
                    .then(|| checked.walk_in(position.get(), body, &targets))
                    .flatten();
                match (walk.as_mut(), walk_in) {
                    (Some(walk), Some(WalkGoal::Into { unit, at })) => walk.to_unit(unit, at),
                    (walk, _) => Self::walk(walk, None),
                }
            }
            let windup = Self::windup(&checked, &rng, id);
            progress.begin(&checked, position.get(), now, windup, dues);
        }
    }

    /// The windup of the cast `checked` of the unit `id`: its action's, spread each way by its
    /// channel's `windup_spread`, a factor drawn even in that spread from the unit's stream of
    /// windups in the running tick, to whole ticks down, as Zero Hour draws and truncates a
    /// hacker's unpack (04-capabilities/actions.md, A channel with no end). A predicting client,
    /// which holds no seed, draws another, and takes the server's start as it comes.
    fn windup(checked: &CheckedAction<'_>, rng: &SimRng, id: StableId) -> Ticks {
        let windup = checked.values.windup;
        let spread = checked.values.channel.and_then(|rule| rule.windup_spread);
        let Some(spread) = spread.filter(|&spread| spread > Num::ZERO) else {
            return windup;
        };
        let draw = rng.open(WINDUP_STREAM, id).fraction();
        let factor = (spread + spread)
            .checked_mul(draw, Rounding::Floor)
            .and_then(|share| (Num::ONE - spread).checked_add(share))
            .expect("a factor below 2");
        let ticks = Num::int(i64::try_from(windup.get()).expect("a windup fits i64"))
            .checked_mul(factor, Rounding::Floor)
            .expect("a windup below twice its ticks");
        Ticks::new(u64::try_from(ticks.floor()).expect("a spread windup is not negative"))
    }

    /// Drops the cast ordered in `progress`, and stops the walk it took when it `approached`.
    fn drop_cast(
        progress: &mut ActionProgress,
        walk: Option<&mut WalkItem<'_, '_>>,
        approached: bool,
        dues: &mut ProgressDues<'_>,
    ) {
        if approached {
            Self::walk(walk, None);
        }
        progress.end(dues);
    }

    /// Walks the unit of `walk`, one that walks, to `to`, or stops it.
    fn walk(walk: Option<&mut WalkItem<'_, '_>>, to: Option<Vec3>) {
        if let Some(walk) = walk {
            walk.to(to);
        }
    }

    /// Collects the casts due this tick, in the order of their caster's stable id, for
    /// `resolve_casts`, from the index of the resolves. A due cast whose caster's tags keep it
    /// from casting, or that lives no more, goes back to its order instead, and so does one
    /// that trips at a unit a trap not friendly to its caster is stuck to, whose trap goes off
    /// in its place (04-capabilities/actions.md, A booby trap goes off as its building is used).
    pub(super) fn collect_casts(
        (tick, book): (Res<'_, SimTick>, Res<'_, ActionBook>),
        mut casters: Query<'_, '_, DueCaster, (Without<Dead>, Casting)>,
        idle: Query<'_, '_, &ActionProgress, (Without<Dead>, NotCasting)>,
        mut indexes: ProgressIndexes<'_>,
        (mut order, mut taken): (Local<'_, Ordered>, Local<'_, Vec<DueUnit>>),
        mut due: ResMut<'_, Due<CastDue>>,
        (mut traps, relations): (HostTraps<'_, '_>, OnMatch<'_, '_, Relations>),
    ) {
        let now = tick.start();
        taken.clear();
        let progress = |entity| {
            let caster = casters.get(entity).ok().map(|caster| caster.progress);
            caster.or_else(|| idle.get(entity).ok())
        };
        indexes.take_resolves(now, ResolveKind::Cast, progress, &mut taken);
        taken.retain(|unit| casters.contains(unit.entity));
        let resolving = taken
            .iter()
            .map(|&DueUnit { id, entity }| Keyed { id, entity });
        let sorted = order.sort(resolving);
        due.refill(sorted.iter().map(|&keyed| CastDue(keyed)));
        due.retain(|&CastDue(Keyed { id, entity })| {
            let mut caster = casters.get_mut(entity).expect("a due caster");
            let underway = caster
                .progress
                .in_progress()
                .expect("a due cast is under way");
            let slot = caster.slots.slot(underway.slot()).expect("a cast's slot");
            let motion = Motion::of(caster.forced);
            let lives = campfire_units::lives(false, caster.life);
            let of = Caster::of(caster.tags, motion, caster.used);
            let kept = CastReads::kept_from(of, lives, Some(slot), &book)
                || Self::trips(&book, slot, underway, now).is_some_and(|host| {
                    let team = *caster.team;
                    let friendly = |trap| relations.get().between(trap, team) == Relation::Friendly;
                    traps.trip(host, now, friendly)
                });
            if kept {
                caster.progress.interrupt(&mut indexes.of(id, entity));
            }
            !kept
        });
    }

    /// The unit the due cast `underway` of `slot` sets off the traps of as it resolves at `now`:
    /// its target, when its action trips; none for another.
    fn trips(
        book: &ActionBook,
        slot: ActionSlot,
        underway: InProgress,
        now: Tick,
    ) -> Option<StableId> {
        let action = book.get(slot.action?)?;
        let Aim::Unit { trips: true, .. } = action.aim else {
            return None;
        };
        match underway.cast_due(now)?.call.aim.target {
            ActionTarget::Unit(host) => Some(host),
            ActionTarget::Point(_) | ActionTarget::None => None,
        }
    }

    /// Resolves the casts `collect_casts` found due, in its order. Their calls share one snapshot
    /// of the living units, read as the batch begins, so no call sees what an earlier one
    /// changed, at once or in Resolve.
    pub(super) fn resolve_casts(world: &mut World) {
        let due = world.resource_mut::<Due<CastDue>>().take();
        if !due.is_empty() {
            let now = world.resource::<SimTick>().start();
            world.script_batch(|batch| {
                for &CastDue(Keyed { id: caster, entity }) in &due {
                    Self::resolve(batch, now, caster, entity);
                }
            });
        }
        world.resource_mut::<Due<CastDue>>().give_back(due);
    }

    /// Runs each cast the mode's scripts gave, in the order given, as `run_scripted_cast` does. Their
    /// calls share one snapshot of the living units, read as the batch begins.
    pub(super) fn run_scripted(world: &mut World) {
        ScriptedCasts::drain(world, |world, casts| {
            let now = world.resource::<SimTick>().start();
            world.script_batch(|batch| {
                for &cast in casts {
                    Self::run_scripted_cast(batch, now, cast);
                }
            });
        });
    }

    /// Runs one cast a script gave: its list, its script and its delivery, as a cast that resolves
    /// runs them, paying nothing, and starts its cooldown; nothing for one `prepare_scripted` finds
    /// no caster or no target for, or whose call fails.
    fn run_scripted_cast(batch: &mut ScriptBatch<'_>, now: Tick, cast: ScriptedCast) {
        let ctx = &batch.ctx().clone();
        let Some(entity) = batch.world().entity_of(cast.caster) else {
            return;
        };
        let Some(mut prepared) = Self::prepare_scripted(batch.world(), ctx, now, cast, entity)
        else {
            return;
        };
        let hook = ListHook::OnResolve.hook();
        let ran = batch.answer(prepared.start, hook, Some(cast.caster), |batch| {
            Self::run(batch, ctx, &mut prepared)?;
            Self::launch(batch.world(), entity, &prepared);
            Ok(())
        });
        if ran == Answered::Ran(()) {
            let ResolvedCast {
                kept, call, values, ..
            } = prepared.resolved;
            let commit = SlotCommit {
                player: kept,
                ..SlotCommit::cooling(call.aim.slot, now, now.after(values.cooldown))
            };
            Cooldowns::with(batch.world(), entity, |_, mut cooldowns| {
                cooldowns.commit(commit);
            })
            .expect("a caster has slot times");
        }
    }

    /// The cast a script gave of `entity`, its call to start at its slot's rank; `None` for a
    /// caster that is dead or out of the scripts' view, that its tags or a forced move keep from
    /// casting, or that has not learned its action or no longer holds it, and for a unit target
    /// that is gone or that the action's filter selects no more (04-capabilities/actions.md, A
    /// script may cast at once).
    fn prepare_scripted(
        world: &World,
        ctx: &Ctx,
        now: Tick,
        cast: ScriptedCast,
        entity: Entity,
    ) -> Option<Prepared> {
        let view = ctx.view();
        view.unit(cast.caster)?;
        let unit = world.entity(entity);
        let book = world.resource::<ActionBook>();
        let caster = Caster::of(
            unit.get::<UnitTags>(),
            Motion::of(unit.contains::<ForcedMove>()),
            unit.get::<UseGroup>(),
        );
        let lives = campfire_units::lives(unit.contains::<Dead>(), unit.get::<Life>());
        if CastReads::kept_from(caster, lives, None, book) {
            return None;
        }
        let slots = unit.get::<ActionSlots>()?;
        let slot = slots.slot_of(cast.action)?;
        let rank = slots.slot(slot).expect("a slot that holds it").rank?;
        let action = book.get(cast.action).expect("an action of the match");
        let allegiance = world.allegiance_of(cast.caster)?;
        let target = action.start_target(cast.target, |id| {
            let target = view.living(id)?;
            Some((view.relation(allegiance.team, target.team), target.tags))
        })?;
        let checked = CheckedAction {
            id: cast.action,
            target,
            action,
            rank,
            values: *action.values(rank),
        };
        let origin = unit.get::<Position>().expect("a caster stands").get();
        let passed = PassedCast {
            caster: cast.caster,
            allegiance,
            checked,
            call: ActionCall {
                aim: SlotAim { slot, target },
                start: ActionStart {
                    origin,
                    charge: None,
                },
            },
        };
        Some(Prepared::of(view, now, &passed))
    }

    /// Resolves each due cast of a unit a client predicts as the server does when the cast's script
    /// runs: one that passes its checks again cools down, and every due cast stops; one whose
    /// caster's tags keep it from casting, or that lives no more, goes back to its order. Its
    /// cost and its effects come from the server.
    pub(super) fn predict_casts<S: UnitSight>(
        clock: TickClock<'_>,
        book: Res<'_, ActionBook>,
        (resources, life): (PlayerRows<'_, '_, PlayerResources>, Res<'_, PoolBook>),
        mut cooldowns: PlayerRowsMut<'_, '_, PlayerCooldowns>,
        targets: Targets<'_, '_, S>,
        mut casters: Query<
            '_,
            '_,
            (
                (Entity, &StableId, &Team),
                (&ActionSlots, &mut ActionProgress),
                &mut SlotTimes,
                UnitPoolsReadOnly,
                Option<&Owner>,
                Option<&UnitTags>,
                Has<ForcedMove>,
                Option<&UseGroup>,
            ),
            (Without<Dead>, Casting),
        >,
        (idle, mut indexes, mut taken): (
            Query<'_, '_, &ActionProgress, (Without<Dead>, NotCasting)>,
            ProgressIndexes<'_>,
            Local<'_, Vec<DueUnit>>,
        ),
    ) {
        let now = clock.start();
        let life = life.life();
        taken.clear();
        let progress = |entity| {
            let caster = casters.get(entity).ok();
            let caster = caster.map(|(_, (_, progress), ..)| progress);
            caster.or_else(|| idle.get(entity).ok())
        };
        indexes.take_resolves(now, ResolveKind::Cast, progress, &mut taken);
        taken.retain(|unit| casters.contains(unit.entity));
        for &DueUnit { id, entity } in &*taken {
            let ((_, _, &team), (slots, mut progress), mut times, pools, owner, tags, forced, used) =
                casters.get_mut(entity).expect("a due caster");
            let dues = &mut indexes.of(id, entity);
            let DueCast {
                call:
                    ActionCall {
                        aim: casting,
                        start,
                    },
                rank,
            } = progress
                .in_progress()
                .and_then(|underway| underway.cast_due(now))
                .expect("a due cast is under way");
            let slot = slots.slot(casting.slot).expect("a cast's slot");
            let reads = CastReads {
                slots,
                caster: Caster::of(tags, Motion::of(forced), used),
                lives: pools.lives(),
                pools: pools.of(life),
                resources: resources.of(owner),
                cooldowns: cooldowns.of(owner),
            };
            if reads.blocked(Some(slot), &book) {
                progress.interrupt(dues);
                continue;
            }
            let living = |id| targets.target_for(team, id);
            let relation = |other| targets.relation(team, other);
            let cast = CastAt {
                book: &book,
                now,
                aim: casting,
                rank: CheckRank::Started(rank),
            };
            let check = reads.check(cast, relation, living);
            let resolved = times.start(check).map(|started| {
                started.checked.resolved(ActionCall {
                    aim: casting,
                    start,
                })
            });
            progress.complete_cast(now, resolved.as_ref(), dues);
            if let Some(resolved) = &resolved {
                let player = cooldowns.of_mut(owner).map(Mut::into_inner);
                Cooldowns::of(&mut times, player).commit(SlotCommit::cast(resolved, now));
            }
        }
    }

    /// Resolves one cast: its script runs, then its effects, cost, cooldown and slot's changes
    /// apply together, or, when the cast no longer passes its checks or it fails, none of them, and
    /// it only stops. Of an item's action, a use of its consumable is spent last, as one used up
    /// empties its slot.
    fn resolve(batch: &mut ScriptBatch<'_>, now: Tick, caster: StableId, entity: Entity) {
        let ctx = &batch.ctx().clone();
        let prepared = Self::prepare(batch.world(), ctx, now, caster, entity);
        let resolved = prepared.and_then(|mut prepared| {
            let hook = ListHook::OnResolve.hook();
            let ran = batch.answer(prepared.start, hook, Some(caster), |batch| {
                Self::pay_resources(batch.world(), ctx, &prepared);
                Self::run(batch, ctx, &mut prepared)?;
                Self::launch(batch.world(), entity, &prepared);
                Ok(())
            });
            match ran {
                Answered::Ran(()) => {
                    Self::pay_pools(batch.world(), entity, &prepared);
                    Some(prepared.resolved)
                }
                Answered::Failed | Answered::Waits => None,
            }
        });
        let world = batch.world();
        ProgressDues::with(world, caster, entity, |world, dues| {
            let [mut unit] = world.entity_mut([entity]);
            let mut progress = unit
                .get_mut::<ActionProgress>()
                .expect("a caster has its progress");
            progress.complete_cast(now, resolved.as_ref(), dues);
        });
        if let Some(resolved) = &resolved {
            let commit = SlotCommit::cast(resolved, now);
            Cooldowns::with(world, entity, |_, mut cooldowns| cooldowns.commit(commit))
                .expect("a caster has slot times");
            CastSpends::spend(world, entity, resolved.call.aim.slot);
        }
    }

    /// Pays the cast's cost in player resources in the call's frame, before its script runs, so a
    /// failed call pays nothing and the script cannot spend what the cost took. The check let a
    /// cost in player resources pass only for a unit a player owns, in a match that keeps them.
    fn pay_resources(world: &World, ctx: &Ctx, prepared: &Prepared) {
        let book = world.resource::<ActionBook>();
        let action = book
            .get(prepared.action)
            .expect("a cast's action is in the book");
        let cost = action.resource_cost(prepared.rank);
        if cost.is_empty() {
            return;
        }
        let owner = prepared
            .owner
            .expect("a unit that pays player resources has an owner");
        let mut frame = ctx.frame();
        let players = frame
            .extension_mut::<PlayersCall>()
            .expect("every call holds the players'");
        let resources = players.resources_mut(owner);
        resources
            .expect("a match that takes player resources keeps them")
            .pay(cost);
    }

    /// Launches the delivery of a cast that ran, before the effects it queued apply.
    fn launch(world: &mut World, entity: Entity, prepared: &Prepared) {
        let from = *world.get::<Position>(entity).expect("a caster stands");
        let ActionCall { aim, start } = prepared.resolved.call;
        let by = Delivering {
            source: prepared.caster,
            action: prepared.action,
            rank: prepared.rank,
            start: Some(start),
            launch: None,
        };
        let book = world.resource::<ActionBook>();
        if let Some(delivery) = book.get(by.action).and_then(|action| action.delivery) {
            let deliver = world.resource::<Deliverers>().of(delivery.capability);
            deliver(world, Launcher { by, delivery }, from.get(), aim.target);
        }
    }

    /// Pays the cost in pools of a cast that ran, after its effects applied.
    fn pay_pools(world: &mut World, entity: Entity, prepared: &Prepared) {
        let life = world.life_pool();
        let mut unit = world.entity_mut(entity);
        let pools = unit.get_components_mut::<UnitPools>();
        let mut pools = pools.expect("a caster's pools").of(life);
        pools.pay(&prepared.resolved.values.cost);
    }

    /// The living unit `id` of the scripts' view, when it does not hide from `team`, as the
    /// server's last Vision stage tells (04-capabilities/vision.md, A hiding unit is no target for
    /// those it hides from).
    fn living_for(world: &World, view: &View, team: Team, id: StableId) -> Option<LivingUnit> {
        let target = view.living(id)?;
        let entity = world.entity_of(id)?;
        let unit = world.entity(entity);
        let sees = ServerForm::sees(unit.get::<SeenBy>(), team);
        (!<Targets<'_, '_>>::hides(unit.get::<UnitTags>(), sees)).then_some(target)
    }

    /// The cast of `entity` checked again, as `Prepared::of` gives it; `None` when it no longer
    /// passes its checks. A
    /// caster out of the scripts' view, a rider that works inside, casts with no script, as its
    /// container's load holds (04-capabilities/interaction.md, A rider may work inside).
    fn prepare(
        world: &World,
        ctx: &Ctx,
        now: Tick,
        caster: StableId,
        entity: Entity,
    ) -> Option<Prepared> {
        let view = ctx.view();
        let unit = world.entity(entity);
        let slots = unit.get::<ActionSlots>().expect("a due caster has slots");
        let progress = unit
            .get::<ActionProgress>()
            .expect("a due caster has progress");
        let times = unit
            .get::<SlotTimes>()
            .expect("a due caster has slot times");
        let DueCast {
            call: ActionCall {
                aim: casting,
                start,
            },
            rank,
        } = progress
            .in_progress()
            .and_then(|underway| underway.cast_due(now))
            .expect("a due caster casts");
        let team = *unit.get::<Team>().expect("a caster has a team");
        let book = world.resource::<ActionBook>();
        let owner = unit.get::<Owner>();
        let pools = unit.get_components::<UnitPoolsReadOnly>();
        let pools = pools.expect("a caster's pools");
        let reads = CastReads {
            slots,
            caster: Caster::of(
                unit.get::<UnitTags>(),
                Motion::of(unit.contains::<ForcedMove>()),
                unit.get::<UseGroup>(),
            ),
            lives: pools.lives(),
            pools: pools.of(world.life_pool()),
            resources: world.owner_resources(owner),
            cooldowns: owner
                .and_then(|owner| world.player_entity(owner.player_slot()))
                .and_then(|player| world.get::<PlayerCooldowns>(player)),
        };
        let living = |id| Self::living_for(world, view, team, id);
        let relation = |other| view.relation(team, other);
        let cast = CastAt {
            book,
            now,
            aim: casting,
            rank: CheckRank::Started(rank),
        };
        let checked = times.start(reads.check(cast, relation, living))?.checked;
        let passed = PassedCast {
            caster,
            allegiance: Allegiance {
                team,
                owner: owner.map(|owner| owner.player_slot()),
            },
            checked,
            call: ActionCall {
                aim: casting,
                start,
            },
        };
        Some(Prepared::of(view, now, &passed))
    }

    /// Queues the prepared cast's `on_resolve` list in the frame, to the unit it aimed at, then
    /// runs its script's `on_resolve`, which queues its own effects after it.
    fn run(
        batch: &mut ScriptBatch<'_>,
        ctx: &Ctx,
        prepared: &mut Prepared,
    ) -> Result<(), CallError> {
        let call = ListCall {
            of: ListsOf::Action(prepared.action, ListHook::OnResolve),
            reached: prepared.resolved.call.aim.target,
        };
        EffectListBook::queue(batch.world(), call, ctx)?;
        let Some(script) = prepared.on_resolve else {
            return Ok(());
        };
        let target = mem::take(&mut prepared.target);
        let caster = ctx.view().unit(prepared.caster);
        let caster = caster.expect("the view holds the caster of a scripted cast");
        let args = (ctx.clone(), caster, target);
        batch.call::<OnResolve>(script, args).map(drop)
    }
}
