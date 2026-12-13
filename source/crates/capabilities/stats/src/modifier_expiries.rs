use std::mem;

use bevy_ecs::resource::Resource;
use bevy_ecs::system::ResMut;
use bevy_ecs::world::World;
use campfire_actions::{ActionBook, ActionTarget, UnslottedCast};
use campfire_declarations::ById;
use campfire_script::{ActionCast, ScriptsWorld};
use campfire_sim::{SimResource, SimTick, SimWorld, StableId};
use campfire_units::UnitsWorld;
use campfire_values::{ActionId, ModifierId, Rank};
use serde::{Deserialize, Serialize};

use crate::modifier_actions::ModifierActions;
use crate::modifier_book::ModifierBook;

/// The instances of modifiers of an expire action that ran out their time since the expiries
/// last ran, in the order they ended, whose actions the next run casts (04-capabilities/stats.md, A
/// modifier may act as it expires). State, as a snapshot between an end and its run holds them.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ModifierExpiries(Vec<ModifierExpiry>);

/// An instance that ran out its time: its carrier, its modifier, its source and its rank, which
/// its action casts at, as the instance is gone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ModifierExpiry {
    pub(crate) carrier: StableId,
    pub(crate) id: ModifierId,
    pub(crate) source: Option<StableId>,
    pub(crate) rank: Rank,
}

impl ModifierExpiries {
    /// Holds `expiry` for the next run.
    pub(crate) fn push(&mut self, expiry: ModifierExpiry) {
        self.0.push(expiry);
    }

    /// Runs, of each instance that ran out its time since the last run, in the order they ended,
    /// its modifier's expire action, by its source, or its carrier for an instance of no source,
    /// at its rank, at its carrier, in a match that runs scripts. An instance whose carrier or
    /// caster the match no longer holds, or whose caster has no team, runs none, as it has no
    /// allegiance to act for.
    pub(crate) fn run(world: &mut World) {
        let expiries = mem::take(&mut world.resource_mut::<Self>().0);
        if !expiries.is_empty() {
            let now = world.resource::<SimTick>().start();
            let actions = world
                .resource::<ById<ModifierId, ModifierActions>>()
                .clone();
            world.script_batch(|batch| {
                let ctx = &batch.ctx().clone();
                for &expiry in &expiries {
                    let action = actions.get(expiry.id).and_then(|actions| actions.expire);
                    let action = action.expect("a modifier of an expiry names its action");
                    if let Some(cast) = Self::cast(batch.world(), action, expiry) {
                        let reached = ActionTarget::Unit(expiry.carrier);
                        UnslottedCast { cast, reached, now }.run(batch, ctx);
                    }
                }
            });
        }
        let mut held = world.resource_mut::<Self>();
        debug_assert!(held.0.is_empty(), "no expiry comes while the expiries run");
        held.0 = expiries;
        held.0.clear();
    }

    /// Drops the instances that ran out, in a match that computes the state but runs no scripts,
    /// which casts no action; a client holds none.
    pub(crate) fn clear(expiries: Option<ResMut<'_, Self>>) {
        if let Some(mut expiries) = expiries {
            expiries.0.clear();
        }
    }

    /// The cast of `action` for `expiry` at its rank, by its source or its carrier, for its
    /// allegiance; none for a carrier or a caster the match no longer holds, or a caster of no
    /// team.
    fn cast(world: &World, action: ActionId, expiry: ModifierExpiry) -> Option<ActionCast> {
        let caster = expiry.source.unwrap_or(expiry.carrier);
        let allegiance = world.allegiance_of(caster)?;
        world.entity_of(expiry.carrier)?;
        let package = world
            .resource::<ActionBook>()
            .get(action)
            .expect("an expire action is in the book")
            .package;
        Some(ActionCast {
            action,
            rank: expiry.rank,
            caster,
            allegiance,
            package,
        })
    }
}

impl SimResource for ModifierExpiries {
    const NAME: &'static str = "stats.modifier_expiries";

    // Each expiry of a modifier the book holds that names an expire action.
    fn check(&self, world: &World) -> bool {
        let book = world.get_resource::<ModifierBook>();
        self.0.iter().all(|expiry| {
            book.is_some_and(|book| book.names().has(expiry.id) && book.get(expiry.id).expires)
        })
    }
}
