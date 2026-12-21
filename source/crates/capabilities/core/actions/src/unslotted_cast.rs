use bevy_ecs::world::World;
use campfire_common::Tick;
use campfire_script::{ActionCast, CallStart, CastCall, Ctx, ScriptBatch, ScriptId, ScriptValue};

use crate::action_book::ActionBook;
use crate::action_target::ActionTarget;
use crate::effect_list_book::{EffectListBook, ListCall};
use crate::list_hook::{ListHook, OnResolve};
use crate::lists_of::ListsOf;

/// An action a unit runs from no slot, as a death's or a pickup's: at once, in tick `now`, with
/// no cost, cooldown or windup, its cast reaching `reached`.
#[derive(Debug, Clone, Copy)]
pub struct UnslottedCast {
    pub cast: ActionCast,
    pub reached: ActionTarget,
    pub now: Tick,
}

impl UnslottedCast {
    /// Runs the cast in one call of `batch`, which `ctx` serves: its action's `on_resolve` list,
    /// then its script's `on_resolve`, its caster's handle whatever its life and its target the
    /// unit reached, or the point; a call that fails applies nothing and is recorded for its
    /// caster.
    pub fn run(self, batch: &mut ScriptBatch<'_>, ctx: &Ctx) {
        let script = self.script(batch.world());
        let Self { cast, reached, now } = self;
        let start = CallStart::cast(CastCall::of(cast), now);
        let hook = ListHook::OnResolve.hook();
        batch.answer(start, hook, Some(cast.caster), |batch| {
            let call = ListCall {
                of: ListsOf::Action(cast.action, ListHook::OnResolve),
                reached,
            };
            EffectListBook::queue(batch.world(), call, ctx)?;
            let Some(script) = script else {
                return Ok(());
            };
            let view = ctx.view();
            let caster = view.unit(cast.caster);
            let caster = caster.expect("the view holds the caster of an unslotted cast");
            let target = match reached {
                ActionTarget::None => ScriptValue::UNIT,
                ActionTarget::Unit(id) => view.unit_value(Some(id)),
                ActionTarget::Point(at) => ScriptValue::of(at),
            };
            batch
                .call::<OnResolve>(script, (ctx.clone(), caster, target))
                .map(drop)
        });
    }

    /// The script of its action, when it has an `on_resolve`.
    fn script(self, world: &World) -> Option<ScriptId> {
        let book = world.resource::<ActionBook>();
        let action = book
            .get(self.cast.action)
            .expect("an unslotted cast's action is loaded");
        action.hook(ListHook::OnResolve.hook())
    }
}
