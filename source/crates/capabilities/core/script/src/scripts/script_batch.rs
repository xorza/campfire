use bevy_ecs::world::World;
use campfire_sim::StableId;

use crate::script_host::budget::Budget;
use crate::script_host::{ScriptHost, ScriptId};
use crate::scripts::call_start::{CallStart, DrawsFrom, Purity, Spent};
use crate::scripts::ctx::Ctx;
use crate::scripts::error::CallError;
use crate::scripts::hook::{Hook, HookDecl};
use crate::scripts::script_args::ScriptArgs;
use crate::scripts::script_budgets::ScriptBudgets;
use crate::scripts::script_failures::ScriptFailures;
use crate::scripts::script_memory::ScriptMemory;
use crate::scripts::script_value::ScriptValue;
use crate::scripts::script_work::ScriptWork;
use crate::scripts::view::call_sight::CallSight;

/// A group of script calls in one stage: they share the view as the stage began, the `ctx` of
/// their calls, and the host, out of the world while they run.
#[derive(Debug)]
pub struct ScriptBatch<'a> {
    pub(super) world: &'a mut World,
    pub(super) host: &'a mut ScriptHost,
    pub(super) ctx: Ctx,
}

impl ScriptBatch<'_> {
    /// The `ctx` of the batch's calls.
    pub const fn ctx(&self) -> &Ctx {
        &self.ctx
    }

    /// Runs one call in the batch's frame: begins `start`, then runs `body`, which queues what
    /// the call does and calls its script; applies the frame in the call's tick when both succeed
    /// and the call writes. A failure applies nothing, for its caller to answer.
    ///
    /// The call reads the view as its viewer, a bot's as its player slot's player and any other's
    /// as the match, and the call it ran in again once it ends.
    pub fn run<T>(
        &mut self,
        start: CallStart,
        body: impl FnOnce(&mut ScriptBatch<'_>) -> Result<T, CallError>,
    ) -> Result<T, CallError> {
        let ctx = self.ctx.clone();
        let view = ctx.view();
        let outer = view.sight();
        view.set_sight(CallSight::of(&start));
        let ran = self.run_framed(&ctx, &start, body);
        view.set_sight(outer);
        ran
    }

    /// Runs the call `start` as `run` says, in its frame.
    fn run_framed<T>(
        &mut self,
        ctx: &Ctx,
        start: &CallStart,
        body: impl FnOnce(&mut ScriptBatch<'_>) -> Result<T, CallError>,
    ) -> Result<T, CallError> {
        // The frame's borrow ends before `body`, which borrows it again.
        let begun = ctx.frame().begin(self.world, start);
        let ran = begun.and_then(|()| body(self));
        if ran.is_ok() && start.purity() == Purity::Writes {
            ctx.apply(self.world);
        }
        ctx.frame().end();
        ran
    }

    /// Runs one call of `hook` as `run` does, and answers its end: a failure is recorded, for
    /// `id` if any, but a budget found spent by a call that waits, which its caller runs again in a
    /// later tick (02-engine-core.md, Operation budgets).
    pub fn answer<T>(
        &mut self,
        start: CallStart,
        hook: Hook,
        id: Option<StableId>,
        body: impl FnOnce(&mut ScriptBatch<'_>) -> Result<T, CallError>,
    ) -> Answered<T> {
        match self.run(start, body) {
            Ok(ran) => Answered::Ran(ran),
            Err(CallError::BudgetSpent) if start.when_spent() == Spent::Waits => Answered::Waits,
            Err(error) => {
                self.record(id, hook, &error);
                Answered::Failed
            }
        }
    }

    /// Calls the hook `H` of `script` with `args` in the running call, which writes, from the
    /// budget it draws from, or from none, as an event past its queue's bound, which only the
    /// limit per call bounds.
    pub fn call<H: HookDecl>(
        &mut self,
        script: ScriptId,
        args: H::Args,
    ) -> Result<ScriptValue, CallError> {
        let draws_from = self.ctx.frame().running().draws_from();
        let called = match draws_from {
            DrawsFrom::Budget => {
                let budget = self.ctx.frame().budget();
                let budget = budget.expect("a call that writes draws from a budget");
                let budgets = self.world.resource_mut::<ScriptBudgets>().into_inner();
                call_in::<H>(self.host, budgets.get_mut(budget), script, args)
            }
            DrawsFrom::Nothing => call_in::<H>(self.host, &mut Budget::new(u64::MAX), script, args),
        };
        self.count::<H>();
        called
    }

    /// Calls the hook `H` of `script` with `args` in the running call, which is pure, from no
    /// budget: only the limit per call bounds it.
    pub fn call_pure<H: HookDecl>(
        &mut self,
        script: ScriptId,
        args: H::Args,
    ) -> Result<ScriptValue, CallError> {
        debug_assert!(
            self.ctx.frame().running().purity() == Purity::Reads,
            "only a pure call draws from no budget"
        );
        let called = call_in::<H>(self.host, &mut Budget::new(u64::MAX), script, args);
        self.count::<H>();
        called
    }

    /// Calls the hook `H` of `script` with `args` in the running call, which reads, from
    /// `budget`, a caller's own, as a bot's think draws from its driver's, with `memory` bound as
    /// `this`: the memory as it found it when the call fails, or leaves it no table or past its
    /// bounds (03-game-scripting.md, A bot keeps a memory between thinks).
    pub fn call_on<H: HookDecl>(
        &mut self,
        budget: &mut Budget,
        script: ScriptId,
        memory: &mut ScriptMemory,
        args: H::Args,
    ) -> Result<ScriptValue, CallError> {
        debug_assert!(
            self.ctx.frame().running().purity() == Purity::Reads,
            "a call from its caller's budget reads"
        );
        let kept = memory.clone();
        let hook = Hook::of::<H>();
        let this = memory.as_engine_mut();
        let called = self
            .host
            .call_on(budget, script, hook.name, this, args.into_engine())
            .map(ScriptValue::of_engine)
            .map_err(CallError::from_script);
        self.count::<H>();
        let called = called.and_then(|value| {
            memory.check(self.host).map_err(CallError::Memory)?;
            Ok(value)
        });
        if called.is_err() {
            *memory = kept;
        }
        called
    }

    /// Counts the operations the last call, of the hook `H`, ran.
    fn count<H: HookDecl>(&mut self) {
        let spent = self.host.spent();
        self.world.resource_mut::<ScriptWork>().ran(H::ROLE, spent);
    }

    /// Records that a call of `hook`, for `id` if any, failed with `error`.
    pub fn record(&mut self, id: Option<StableId>, hook: Hook, error: &CallError) {
        self.world
            .resource_mut::<ScriptFailures>()
            .record(id, hook, error);
    }

    pub const fn world(&mut self) -> &mut World {
        self.world
    }
}

/// What became of a hook's call: it ran and gave `T`; it failed, and its failure is recorded; or
/// it found its budget spent and waits, unrecorded, for a later tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answered<T> {
    Ran(T),
    Failed,
    Waits,
}

/// Calls the hook `H` of `script` with `args` on `host`, drawing from `budget`.
fn call_in<H: HookDecl>(
    host: &mut ScriptHost,
    budget: &mut Budget,
    script: ScriptId,
    args: H::Args,
) -> Result<ScriptValue, CallError> {
    let hook = Hook::of::<H>();
    host.call(budget, script, hook.name, args.into_engine())
        .map(ScriptValue::of_engine)
        .map_err(CallError::from_script)
}
