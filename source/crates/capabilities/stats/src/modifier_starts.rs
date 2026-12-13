use std::mem;

use bevy_ecs::resource::Resource;
use bevy_ecs::system::ResMut;
use bevy_ecs::world::World;
use campfire_actions::{ActionBook, ActionTarget, UnslottedCast};
use campfire_declarations::ById;
use campfire_script::{ActionCast, ScriptsWorld};
use campfire_sim::{SimResource, SimTick, SimWorld, StableId};
use campfire_units::UnitsWorld;
use campfire_values::{ActionId, ModifierId};
use serde::{Deserialize, Serialize};

use crate::modifier_actions::ModifierActions;
use crate::modifier_book::ModifierBook;
use crate::modifiers::Modifiers;

/// The instances of modifiers of a start action that started since the starts last ran, in the
/// order they started, whose actions the next run casts (04-capabilities/stats.md, A modifier's
/// start may cast an action). State, as a snapshot between a start and its run holds them.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ModifierStarts(Vec<ModifierStart>);

/// An instance that started: its carrier, its modifier and its source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ModifierStart {
    pub(crate) carrier: StableId,
    pub(crate) id: ModifierId,
    pub(crate) source: Option<StableId>,
}

impl ModifierStarts {
    /// Holds `start` for the next run.
    pub(crate) fn push(&mut self, start: ModifierStart) {
        self.0.push(start);
    }

    /// Runs, of each instance that started since the last run, in the order they started, its
    /// modifier's start action, by its source, or its carrier for an instance of no source, at its
    /// rank, at its carrier, in a match that runs scripts. An instance an earlier call ended, or
    /// whose caster the match no longer holds or has no team, runs none, as it has no allegiance
    /// to act for.
    pub(crate) fn run(world: &mut World) {
        let starts = mem::take(&mut world.resource_mut::<Self>().0);
        if !starts.is_empty() {
            let now = world.resource::<SimTick>().start();
            let actions = world
                .resource::<ById<ModifierId, ModifierActions>>()
                .clone();
            world.script_batch(|batch| {
                let ctx = &batch.ctx().clone();
                for &start in &starts {
                    let action = actions.get(start.id).and_then(|actions| actions.start);
                    let action = action.expect("a modifier of a start names its action");
                    if let Some(cast) = Self::cast(batch.world(), action, start) {
                        let reached = ActionTarget::Unit(start.carrier);
                        UnslottedCast { cast, reached, now }.run(batch, ctx);
                    }
                }
            });
        }
        let mut held = world.resource_mut::<Self>();
        debug_assert!(held.0.is_empty(), "no start comes while the starts run");
        held.0 = starts;
        held.0.clear();
    }

    /// Drops the instances that started, in a match that computes the state but runs no scripts,
    /// which casts no action; a client holds none.
    pub(crate) fn clear(starts: Option<ResMut<'_, Self>>) {
        if let Some(mut starts) = starts {
            starts.0.clear();
        }
    }

    /// The cast of `action` for `start` at the rank of its instance, by its source or its
    /// carrier, for its allegiance; none for an instance its carrier no longer carries, or a
    /// caster the match no longer holds or of no team.
    fn cast(world: &World, action: ActionId, start: ModifierStart) -> Option<ActionCast> {
        let caster = start.source.unwrap_or(start.carrier);
        let allegiance = world.allegiance_of(caster)?;
        let carrier = world.entity_of(start.carrier)?;
        let modifiers = world.get::<Modifiers>(carrier)?;
        let rank = modifiers.get(start.id, start.source)?.instance.rank;
        let package = world
            .resource::<ActionBook>()
            .get(action)
            .expect("a start action is in the book")
            .package;
        Some(ActionCast {
            action,
            rank,
            caster,
            allegiance,
            package,
        })
    }
}

impl SimResource for ModifierStarts {
    const NAME: &'static str = "stats.modifier_starts";

    // Each start of a modifier the book holds that names a start action.
    fn check(&self, world: &World) -> bool {
        let book = world.get_resource::<ModifierBook>();
        self.0.iter().all(|start| {
            book.is_some_and(|book| book.names().has(start.id) && book.get(start.id).starts)
        })
    }
}
