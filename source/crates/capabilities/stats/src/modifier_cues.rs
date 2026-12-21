use std::fmt::Debug;
use std::mem;

use bevy_ecs::resource::Resource;
use bevy_ecs::system::ResMut;
use bevy_ecs::world::World;
use campfire_actions::{ActionBook, ActionTarget, UnslottedCast};
use campfire_declarations::ById;
use campfire_script::{ActionCast, ScriptsWorld};
use campfire_sim::{SimResource, SimTick, SimWorld, StableId};
use campfire_units::UnitsWorld;
use campfire_values::{ActionId, Allegiance, ModifierId, Rank};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::modifier_actions::ModifierActions;
use crate::modifier_book::{ModifierBook, ModifierEntry};
use crate::modifiers::Modifiers;

/// The instances of modifiers that reached a moment their modifier casts an action at, since the
/// cues last ran, in the order they reached it, whose actions the next run casts. State, as a
/// snapshot between a moment and its run holds them.
#[derive(Resource, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
// The cue's own bounds serialize it, where serde's inferred `Deserialize<'de>` clashes with them.
#[serde(bound = "")]
pub(crate) struct ModifierCues<C: ModifierCue>(Vec<C>);

/// A moment of an instance that casts its modifier's action: a start or an expiry.
pub(crate) trait ModifierCue:
    Debug + Copy + Eq + Send + Sync + Serialize + DeserializeOwned + 'static
{
    /// The name of the snapshot's resource of the cues.
    const NAME: &'static str;

    /// The instance's carrier.
    fn carrier(self) -> StableId;

    /// The instance's modifier.
    fn id(self) -> ModifierId;

    /// The instance's source; none for an instance of no source.
    fn source(self) -> Option<StableId>;

    /// The action, of a modifier's actions, cast at the moment.
    fn action(actions: &ModifierActions) -> Option<ActionId>;

    /// Whether `entry`'s modifier names an action of the moment.
    fn names(entry: &ModifierEntry) -> bool;

    /// The instance the action casts for; none for an instance the cue no longer finds.
    fn cast_for(self, world: &World) -> Option<CastFor>;
}

/// The instance an action of its modifier casts for: its carrier, its source, none for an
/// instance of no source, its rank, and the allegiance its application acted for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CastFor {
    pub(crate) carrier: StableId,
    pub(crate) source: Option<StableId>,
    pub(crate) rank: Rank,
    pub(crate) side: Option<Allegiance>,
}

/// An instance that started (04-capabilities/stats.md, A modifier's start may cast an action):
/// its carrier, its modifier and its source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ModifierStart {
    pub(crate) carrier: StableId,
    pub(crate) id: ModifierId,
    pub(crate) source: Option<StableId>,
}

/// An instance that ran out its time (04-capabilities/stats.md, A modifier may act as it
/// expires): its carrier, its modifier, its source, and its rank and side, which its action
/// casts by, as the instance is gone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ModifierExpiry {
    pub(crate) carrier: StableId,
    pub(crate) id: ModifierId,
    pub(crate) source: Option<StableId>,
    pub(crate) rank: Rank,
    pub(crate) side: Option<Allegiance>,
}

impl<C: ModifierCue> Default for ModifierCues<C> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<C: ModifierCue> ModifierCues<C> {
    /// Holds `cue` for the next run.
    pub(crate) fn push(&mut self, cue: C) {
        self.0.push(cue);
    }

    /// Runs, of each cue since the last run, by its instance's carrier, modifier and source, its
    /// modifier's action of the moment, as `cast` casts it, at its carrier, in a match that runs
    /// scripts: not in the order they came, which the order a pass met its units gives, and Bevy
    /// promises none (02-engine-core.md, Structural rules). A cue whose instance is gone, or that
    /// `cast` finds none to act for, runs none.
    pub(crate) fn run(world: &mut World) {
        let mut cues = mem::take(&mut world.resource_mut::<Self>().0);
        let instance = |cue: &C| (cue.carrier(), cue.id(), cue.source());
        cues.sort_unstable_by_key(instance);
        debug_assert!(
            cues.windows(2)
                .all(|two| two[0] == two[1] || instance(&two[0]) != instance(&two[1])),
            "the cues of one instance in a run are one cue"
        );
        if !cues.is_empty() {
            let now = world.resource::<SimTick>().start();
            let actions = world
                .resource::<ById<ModifierId, ModifierActions>>()
                .clone();
            world.script_batch(|batch| {
                let ctx = &batch.ctx().clone();
                for &cue in &cues {
                    let action = actions.get(cue.id()).and_then(C::action);
                    let action = action.expect("a cued modifier names its action");
                    let carrier = cue.carrier();
                    let of = cue.cast_for(batch.world());
                    if let Some(cast) = of.and_then(|of| cast(batch.world(), action, of)) {
                        let reached = ActionTarget::Unit(carrier);
                        UnslottedCast { cast, reached, now }.run(batch, ctx);
                    }
                }
            });
        }
        let mut held = world.resource_mut::<Self>();
        debug_assert!(held.0.is_empty(), "no cue comes while the cues run");
        held.0 = cues;
        held.0.clear();
    }

    /// Drops the cues, in a match that computes the state but runs no scripts, which casts no
    /// action; a client holds none.
    pub(crate) fn clear(cues: Option<ResMut<'_, Self>>) {
        if let Some(mut cues) = cues {
            cues.0.clear();
        }
    }
}

/// The cast of `action` for the instance `of`, at its rank: by its source, for the source's
/// allegiance, or by its carrier, for the carrier's, for an instance of no source; by its
/// carrier, for the side its application acted for, once the match no longer holds its source
/// (04-capabilities/stats.md, A gone source's side acts through the carrier). None for a caster
/// of no team, or a gone source of no side.
pub(crate) fn cast(world: &World, action: ActionId, of: CastFor) -> Option<ActionCast> {
    let CastFor {
        carrier,
        source,
        rank,
        side,
    } = of;
    let (caster, allegiance) = match source {
        Some(source) if world.entity_of(source).is_some() => (source, world.allegiance_of(source)?),
        Some(_) => (carrier, side?),
        None => (carrier, world.allegiance_of(carrier)?),
    };
    let package = world
        .resource::<ActionBook>()
        .get(action)
        .expect("a cued action is in the book")
        .package;
    Some(ActionCast {
        action,
        rank,
        caster,
        allegiance,
        package,
    })
}

impl ModifierCue for ModifierStart {
    const NAME: &'static str = "stats.modifier_starts";

    fn carrier(self) -> StableId {
        self.carrier
    }

    fn id(self) -> ModifierId {
        self.id
    }

    fn source(self) -> Option<StableId> {
        self.source
    }

    fn action(actions: &ModifierActions) -> Option<ActionId> {
        actions.start
    }

    fn names(entry: &ModifierEntry) -> bool {
        entry.starts
    }

    // The instance as it is now; none for one an earlier cast ended.
    fn cast_for(self, world: &World) -> Option<CastFor> {
        let carrier = world.entity_of(self.carrier)?;
        let modifiers = world.get::<Modifiers>(carrier)?;
        let instance = modifiers.get(self.id, self.source)?.instance;
        Some(CastFor {
            carrier: self.carrier,
            source: self.source,
            rank: instance.rank,
            side: instance.side,
        })
    }
}

impl ModifierCue for ModifierExpiry {
    const NAME: &'static str = "stats.modifier_expiries";

    fn carrier(self) -> StableId {
        self.carrier
    }

    fn id(self) -> ModifierId {
        self.id
    }

    fn source(self) -> Option<StableId> {
        self.source
    }

    fn action(actions: &ModifierActions) -> Option<ActionId> {
        actions.expire
    }

    fn names(entry: &ModifierEntry) -> bool {
        entry.expires
    }

    // The instance as it ran out; none for a carrier the match no longer holds.
    fn cast_for(self, world: &World) -> Option<CastFor> {
        world.entity_of(self.carrier)?;
        Some(CastFor {
            carrier: self.carrier,
            source: self.source,
            rank: self.rank,
            side: self.side,
        })
    }
}

impl<C: ModifierCue> SimResource for ModifierCues<C> {
    const NAME: &'static str = C::NAME;

    // Each cue of a modifier the book holds that names an action of its moment.
    fn check(&self, world: &World) -> bool {
        let book = world.get_resource::<ModifierBook>();
        self.0.iter().all(|cue| {
            book.is_some_and(|book| book.names().has(cue.id()) && C::names(book.get(cue.id())))
        })
    }
}
