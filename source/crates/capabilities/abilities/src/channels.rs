//! The channels units run, in Hit: their hooks on the server, and on a client their cut and their
//! end alone.

use core::num::NonZeroU32;

use bevy_ecs::entity::Entity;
use bevy_ecs::query::Has;
use bevy_ecs::system::{Local, Query, Res, ResMut};
use bevy_ecs::world::World;
use campfire_actions::{
    ActionBook, ActionCall, ActionProgress, ActionSlot, ActionSlots, Caster, ChannelCall,
    ChannelStep, EffectListBook, InProgress, ListCall, ListHook, ListsOf, OnChannelTick,
    ProgressDues, ProgressIndexes, UseGroup,
};
use campfire_common::Tick;
use campfire_players::{GainKind, PlayersWorld};
use campfire_script::{
    ActionCast, CallStart, CastCall, Ctx, Hook, HookAnswer, HookDecl, ScriptBatch, ScriptRole,
    ScriptValue, ScriptsWorld, Unit,
};
use campfire_sim::{DueUnit, Keyed, SimTick, StableId};
use campfire_stats::{Held, HeldModifiers};
use campfire_units::{Casting, Due, ForcedMove, Owner, TrackLevels};
use campfire_values::{Allegiance, Motion, Team, UnitTags};

use crate::Abilities;

/// A unit whose channel is due, keyed by its stable id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ChannelDue(Keyed);

/// What a channel's step reads of its unit before it writes: whether its tags or its motion
/// keep the unit from the channel it runs. The server's step and a client's predicted one each
/// fill it, so the rule of a step is held once.
#[derive(Debug, Clone, Copy)]
struct ChannelRead {
    blocked: bool,
}

impl ChannelRead {
    /// Of the channel `progress` runs, if one runs, in a slot of `slots`, by `caster`: the slot
    /// as it stood when the channel began, of the channel's action, which the slot holds no more
    /// once its cast spent the last use of what filled it (04-capabilities/actions.md, A last use
    /// empties its slot under its channel).
    fn of(
        book: &ActionBook,
        slots: &ActionSlots,
        progress: &ActionProgress,
        caster: Caster<'_>,
    ) -> Self {
        let channel = progress.in_progress().and_then(InProgress::channel_call);
        let began = channel.and_then(|channel| {
            let slot = slots.slot(channel.call.aim.slot)?;
            Some(ActionSlot {
                action: Some(channel.action),
                ..slot
            })
        });
        Self {
            blocked: caster.blocked(began, book),
        }
    }

    /// Cuts the channel of `progress` when its unit is kept from it, then steps it at `now`.
    fn step(
        self,
        now: Tick,
        book: &ActionBook,
        progress: &mut ActionProgress,
        dues: &mut ProgressDues<'_>,
    ) -> ChannelStep {
        if self.blocked {
            progress.cut_channel(dues);
        }
        progress.step_channel(now, book, dues)
    }
}

#[derive(Debug)]
pub struct Channeling;

/// `on_interrupt(ctx, caster, target)`: a channel cut before its end.
#[derive(Debug)]
pub(crate) struct OnInterrupt;

impl HookDecl for OnInterrupt {
    const NAME: &'static str = "on_interrupt";
    const ANSWERS: HookAnswer = HookAnswer::Event;
    const ROLE: ScriptRole = ScriptRole::Action;
    const PARAMS: &'static [&'static str] = &["ctx", "caster", "target"];
    type Args = (Ctx, Unit, ScriptValue);
}

impl Channeling {
    /// Runs each unit's channel in Hit, in the order of its stable id, after the casts resolve: a
    /// cut one's `on_interrupt`, then a due tick's pay and its `on_channel_tick`, each a call of
    /// the channel's action at its rank from the unit, in its player's budget; and one at its end
    /// ends, as does a wind-down at its own. A unit whose tags keep it from casting has its
    /// channel cut. A channel's calls share one snapshot of the units, read as the batch begins.
    /// A channel that still runs holds its action's `hold` on its unit this tick, from the unit at
    /// its rank.
    pub(super) fn run_channels(world: &mut World) {
        let due = world.resource_mut::<Due<ChannelDue>>().take();
        if !due.is_empty() {
            Self::run(world, &due);
        }
        world.resource_mut::<Due<ChannelDue>>().give_back(due);
    }

    /// Collects the units whose channel is due, by stable id, for `run_channels`: those the
    /// index of the channels holds, which it forgets once their channel ends.
    pub(super) fn collect_channels(
        units: Query<'_, '_, &ActionProgress, Casting>,
        mut indexes: ProgressIndexes<'_>,
        (tick, mut held): (Res<'_, SimTick>, Local<'_, Vec<DueUnit>>),
        mut due: ResMut<'_, Due<ChannelDue>>,
    ) {
        held.clear();
        indexes.channels(tick.start(), &mut held);
        held.retain(|unit| {
            let runs = units
                .get(unit.entity)
                .is_ok_and(ActionProgress::is_channel_due);
            if !runs {
                indexes.forget_channel(unit.entity);
            }
            runs
        });
        // The index holds each at once, so by stable id alone.
        debug_assert!(held.is_sorted_by_key(|unit| unit.id));
        due.refill(
            held.iter()
                .map(|&DueUnit { id, entity }| ChannelDue(Keyed { id, entity })),
        );
    }

    /// Runs the channels of `due`, in order.
    fn run(world: &mut World, due: &[ChannelDue]) {
        let now = world.resource::<SimTick>().start();
        world.script_batch(|batch| {
            for &ChannelDue(Keyed { id, entity }) in due {
                let step = Self::step_channel(batch.world(), now, id, entity);
                for call in step.interrupted.into_iter().flatten() {
                    Self::channel_call::<OnInterrupt>(batch, now, id, entity, call, None);
                }
                if let Some(call) = step.ticked {
                    Self::pay(batch.world(), entity, call);
                    let list = Some(ListHook::OnChannelTick);
                    Self::channel_call::<OnChannelTick>(batch, now, id, entity, call, list);
                }
            }
        });
        for &ChannelDue(Keyed { id, entity }) in due {
            let progress = world.get::<ActionProgress>(entity);
            let held = progress.and_then(|progress| {
                Self::channel_hold(world.resource::<ActionBook>(), progress, id)
            });
            if let Some(held) = held {
                world.resource_mut::<HeldModifiers>().hold(held);
            }
        }
    }

    /// The `hold` the channel `progress` runs holds on its unit `id`, from the unit at its rank;
    /// none with no channel running or no hold.
    fn channel_hold(book: &ActionBook, progress: &ActionProgress, id: StableId) -> Option<Held> {
        let channel = progress.in_progress()?.channel_call()?;
        let hold = book.get(channel.action)?.hold?;
        Some(Held {
            target: id,
            modifier: hold,
            source: Some(id),
            action: Some(channel.action),
            rank: channel.rank,
        })
    }

    /// Pays the owner of `entity` what a tick of its channel `call` pays, as the channel's action
    /// says, by the unit's level on its track; a unit of no player, or a pay its resource cannot
    /// hold, pays nothing (04-capabilities/actions.md, A channel with no end).
    fn pay(world: &mut World, entity: Entity, call: ChannelCall) {
        let book = world.resource::<ActionBook>();
        let Some(pay) = book
            .get(call.action)
            .and_then(|action| action.pays.as_ref())
        else {
            return;
        };
        let unit = world.entity(entity);
        let level = pay.track.map_or(NonZeroU32::MIN, |track| {
            unit.get::<TrackLevels>()
                .map_or(NonZeroU32::MIN, |levels| levels.level(track))
        });
        let (resource, amount) = (pay.resource, i64::from(pay.amount(level)));
        let Some(player_slot) = unit.get::<Owner>().map(|owner| owner.player_slot()) else {
            return;
        };
        if let Some(mut resources) = world.player_resources_mut(player_slot) {
            resources.gain(resource, amount, GainKind::Channel);
        }
    }

    /// Runs the channel of `entity` at `now`, as `run_channels` does, and gives back the hooks due.
    fn step_channel(world: &mut World, now: Tick, id: StableId, entity: Entity) -> ChannelStep {
        let unit = world.entity(entity);
        let slots = unit
            .get::<ActionSlots>()
            .expect("a unit whose channel runs has slots");
        let progress = unit
            .get::<ActionProgress>()
            .expect("a unit whose channel runs has progress");
        let forced = unit.contains::<ForcedMove>();
        let book = world.resource::<ActionBook>();
        let caster = Caster::of(unit.get(), Motion::of(forced), unit.get());
        let read = ChannelRead::of(book, slots, progress, caster);
        // The book's own, which a clone shares, as the world lends no resource beside a part.
        let book = book.clone();
        let step = ProgressDues::change(world, id, entity, |progress, dues| {
            read.step(now, &book, progress, dues)
        });
        step.expect("a unit whose channel runs has progress")
    }

    /// Runs the hook `H` of the channel `call` of `caster`, the unit of `entity`, of its action at
    /// its rank, as the action started, with the unit and the target: the action's `list`, the one
    /// that runs before `H`, queued at the target when it holds any effect, then the action's
    /// script's `H`, when it defines it
    /// (04-capabilities/actions.md, A channel's tick has its list); a failed call applies
    /// nothing, and is recorded.
    fn channel_call<H: HookDecl<Args = (Ctx, Unit, ScriptValue)>>(
        batch: &mut ScriptBatch<'_>,
        now: Tick,
        caster: StableId,
        entity: Entity,
        call: ChannelCall,
        list: Option<ListHook>,
    ) {
        let hook = Hook::of::<H>();
        debug_assert!(list.is_none_or(|list| list.hook() == hook));
        let ctx = &batch.ctx().clone();
        let ChannelCall {
            call: ActionCall { aim, start },
            action: id,
            rank,
        } = call;
        let world = batch.world();
        let owner = world.get::<Owner>(entity).map(|owner| owner.player_slot());
        let team = *world.get::<Team>(entity).expect("a channeler has a team");
        let book = world.resource::<ActionBook>();
        let action = book.get(id).expect("a channel's action is in the book");
        let lists = world.resource::<EffectListBook>();
        let list = list
            .map(|list| ListsOf::Action(id, list))
            .filter(|&of| !lists.of(of).is_empty());
        let script = action.hook(hook).zip(ctx.view().unit(caster));
        if list.is_none() && script.is_none() {
            return;
        }
        let cast = ActionCast {
            action: id,
            rank,
            caster,
            allegiance: Allegiance { team, owner },
            package: action.package,
        };
        let start = CallStart::cast(
            CastCall {
                start: Some(start),
                payer: owner,
                ..CastCall::of(cast)
            },
            now,
        );
        let target = Abilities::target(ctx.view(), aim.target);
        batch.answer(start, hook, Some(caster), |batch| {
            if let Some(of) = list {
                let reached = aim.target;
                EffectListBook::queue(batch.world(), ListCall { of, reached }, ctx)?;
            }
            let Some((script, handle)) = script else {
                return Ok(());
            };
            let args = (ctx.clone(), handle, target);
            batch.call::<H>(script, args).map(drop)
        });
    }

    /// Runs each channel of a unit a client predicts as the server does, with no call: a cut one's
    /// record clears, and one at its end ends, as the hooks' effects come from the server; one
    /// that still runs holds its `hold`, as on the server.
    pub(super) fn predict_channels(
        tick: Res<'_, SimTick>,
        book: Res<'_, ActionBook>,
        mut held: ResMut<'_, HeldModifiers>,
        mut units: Query<
            '_,
            '_,
            (
                &ActionSlots,
                &mut ActionProgress,
                Option<&UnitTags>,
                Has<ForcedMove>,
                Option<&UseGroup>,
            ),
            Casting,
        >,
        mut indexes: ProgressIndexes<'_>,
        mut due: Local<'_, Vec<DueUnit>>,
    ) {
        let now = tick.start();
        due.clear();
        indexes.channels(now, &mut due);
        for &DueUnit { id, entity } in &*due {
            let Ok((slots, mut progress, tags, forced, used)) = units.get_mut(entity) else {
                indexes.forget_channel(entity);
                continue;
            };
            if !progress.is_channel_due() {
                indexes.forget_channel(entity);
                continue;
            }
            let dues = &mut indexes.of(id, entity);
            let caster = Caster::of(tags, Motion::of(forced), used);
            let read = ChannelRead::of(&book, slots, &progress, caster);
            read.step(now, &book, &mut progress, dues);
            if !progress.is_channel_due() {
                indexes.forget_channel(entity);
            }
            if let Some(hold) = Self::channel_hold(&book, &progress, id) {
                held.hold(hold);
            }
        }
    }
}
