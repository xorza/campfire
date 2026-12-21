use campfire_actions::{
    ActionBook, ActionTarget, EffectListBook, ListCall, ListHook, ListsOf, Reached, ShotDamage,
};
use campfire_math::Vec3;
use campfire_script::{ActionCast, CallStart, CastCall, ScriptBatch};
use campfire_sim::{SimTick, StableId};
use campfire_values::{Allegiance, Hit};

use crate::delivering::Delivering;

/// What a delivery carrying `payload` reached, as `hit` says: a unit it hit, whose hook is
/// `on_hit`, or its end, whose hook is `on_end`. One record for every delivery, which the hooks
/// run for an action's and combat answers for an attack's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Delivered {
    pub payload: DeliveredPayload,
    pub reach: Reached,
    pub hit: Hit,
}

/// What a delivery carries: what an action's delivery belongs to, whose hooks and lists its hits
/// and its end run, or a ranged attack's shot, whose damage combat deals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveredPayload {
    Action(Delivering),
    Attack(AttackShot),
}

/// An attack's shot: `source`'s, of `allegiance` as it fired, with its `damage`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttackShot {
    pub source: StableId,
    pub allegiance: Allegiance,
    pub damage: ShotDamage,
}

impl AttackShot {
    /// Runs the `on_end` list of its weapon at `at`, where the shot ended, with the `hit` of a
    /// projectile's end, none for a shot of no projectile, which ends where it strikes: from its
    /// attacker, of its allegiance as it fired, at its weapon's rank, from its player's budget; a
    /// weapon of no such list runs nothing (04-capabilities/combat.md, A weapon's end may run a
    /// list).
    pub fn end(self, batch: &mut ScriptBatch<'_>, at: Vec3, hit: Option<Hit>) {
        let Self {
            source,
            allegiance,
            damage,
        } = self;
        let of = ListsOf::Action(damage.action, ListHook::OnEnd);
        let world = batch.world();
        if world.resource::<EffectListBook>().of(of).is_empty() {
            return;
        }
        let package = world
            .resource::<ActionBook>()
            .get(damage.action)
            .expect("a shot's weapon is in the book")
            .package;
        let cast = ActionCast {
            action: damage.action,
            rank: damage.rank,
            caster: source,
            allegiance,
            package,
        };
        let start = CallStart::cast(
            CastCall {
                hit,
                payer: allegiance.owner,
                ..CastCall::of(cast)
            },
            world.resource::<SimTick>().start(),
        );
        let ctx = batch.ctx().clone();
        let reached = ActionTarget::Point(at);
        batch.answer(start, ListHook::OnEnd.hook(), Some(source), |batch| {
            EffectListBook::queue(batch.world(), ListCall { of, reached }, &ctx)
        });
    }
}
