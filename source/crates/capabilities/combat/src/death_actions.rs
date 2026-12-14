use std::collections::BTreeMap;

use bevy_ecs::system::Local;
use bevy_ecs::world::World;
use campfire_actions::{ActionBook, ActionTarget, Aim, LoadedAction, UnslottedCast};
use campfire_common::{DeclaredName, Tick};
use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, PerId};
use campfire_deliveries::Deliveries;
use campfire_script::{ActionCast, Ctx, ScriptBatch, ScriptsWorld};
use campfire_sim::{EntityIndex, SimTick, StableId};
use campfire_units::{Deaths, Fallen};
use campfire_values::{
    ActionId, Allegiance, Bits256, DeathKind, NameId, Named, Rank, UnitType, UnknownName,
};

use crate::combat_data::CombatData;
use crate::death_action_data::DeathActionData;
use crate::error::DeathError;

/// The actions of the kind `death` a unit type runs as its unit dies, in the order its
/// `combat.deaths` names them (04-capabilities/combat.md, A death runs its type's death actions).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeathActions(Box<[DeathAction]>);

/// A death action of a type, and the death kinds it runs for, by index, all of them for an action
/// that names none (04-capabilities/combat.md, A death action may test the kind).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DeathAction {
    action: ActionId,
    deaths: Bits256,
}

impl PerId<UnitType> for DeathActions {
    const SCRIPTS_ONLY: bool = false;
}

/// A death of the tick, as the death actions read it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DeathRun {
    fallen: Fallen,
    killer: Option<StableId>,
    kind: DeathKind,
}

impl DeathActions {
    /// The death actions of each unit type with a `combat.deaths`, a delivery's among them, as a
    /// strike's bomb runs its own as it ends (09-zero-hour.md, A bomb's gas is its death's
    /// delivery), each an action of its package, with the death kinds it runs for; an error for a name the package does not
    /// have, or a death kind the mode does not.
    pub(crate) fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let actions = cx.book::<ActionBook>()?;
        let names = cx.names_if::<DeathKind>()?;
        let mut kinds = BTreeMap::new();
        for loaded in LoadedAction::all(cx)? {
            let Some(data) = loaded.section::<DeathActionData>() else {
                continue;
            };
            let mut deaths = if data.deaths.is_empty() {
                Bits256::ALL
            } else {
                Bits256::NONE
            };
            for name in &data.deaths {
                let kind = names.and_then(|names| names.named(name.as_str()));
                let kind = kind.ok_or_else(|| {
                    loaded
                        .at()
                        .unknown(UnknownName::new(DeathKind::NAMES, name))
                })?;
                deaths = deaths.with(kind.index());
            }
            kinds.insert(loaded.action, deaths);
        }
        let mut book = ByIdBuilder::default();
        for unit in cx.types() {
            let Some(data) = unit.data.section::<CombatData>() else {
                continue;
            };
            if data.deaths.is_empty() {
                continue;
            }
            let action = |name: &DeclaredName| {
                actions
                    .names()
                    .try_named((unit.package, name.as_str()))
                    .map_err(|name| unit.at().unknown(name))
            };
            let deaths = data.deaths.iter().map(|name| {
                let action = action(name)?;
                // The rule of the deaths refuses the name of another kind, whichever runs first.
                let deaths = kinds.get(&action).copied().ok_or_else(|| {
                    let problem = DeathError::NotDeath(name.clone());
                    unit.at().rule(problem)
                })?;
                Ok(DeathAction { action, deaths })
            });
            book.set(
                unit.unit_type,
                Self(deaths.collect::<Result<_, BookError>>()?),
            );
        }
        Ok(book.build())
    }

    /// Runs the death actions of the tick's deaths, death by death in the record's order, each
    /// action in its type's order, in one call each: the dead unit acting, for its allegiance as
    /// it died. An action whose `when` its tags as it died fail runs not; one that aims at a unit
    /// runs only at a killer its filter selects, by how the dead unit's team regards the
    /// killer's, alive or not, and reaches it; one that aims at nothing reaches nothing. A unit of
    /// no team runs none, as it has no allegiance to act for. A call that fails applies nothing
    /// and is recorded. Then the delivery of each action that has one sets out from the dead
    /// unit's place, in the calls' order, as a drop's does from its aircraft.
    pub(crate) fn run(
        world: &mut World,
        (mut runs, mut casts): (Local<'_, Vec<DeathRun>>, Local<'_, Vec<UnslottedCast>>),
    ) {
        runs.clear();
        runs.extend(world.resource::<Deaths>().iter().map(|death| DeathRun {
            fallen: death.fallen,
            killer: death.killer,
            kind: death.kind,
        }));
        if runs.is_empty() {
            return;
        }
        let now = world.resource::<SimTick>().start();
        casts.clear();
        world.script_batch(|batch| {
            let ctx = &batch.ctx().clone();
            for &run in &*runs {
                Self::die(batch, ctx, now, run, &mut casts);
            }
        });
        Deliveries::set_out(world, &casts);
    }

    /// Runs the death actions of `run`'s unit, each cast pushed to `casts`.
    fn die(
        batch: &mut ScriptBatch<'_>,
        ctx: &Ctx,
        now: Tick,
        run: DeathRun,
        casts: &mut Vec<UnslottedCast>,
    ) {
        let DeathRun {
            fallen,
            killer,
            kind,
        } = run;
        let Some(team) = fallen.team else {
            return;
        };
        let world = batch.world();
        let entity = world
            .resource::<EntityIndex>()
            .get(fallen.id)
            .expect("a unit that died stands through its tick");
        let &unit_type = world.get::<UnitType>(entity).expect("a unit has a type");
        let book = world.resource::<ById<UnitType, Self>>();
        let count = book.get(unit_type).map_or(0, |deaths| deaths.0.len());
        let allegiance = Allegiance {
            team,
            owner: fallen.owner,
        };
        for at in 0..count {
            let world = batch.world();
            let deaths = world.resource::<ById<UnitType, Self>>();
            let DeathAction { action, deaths } =
                deaths.get(unit_type).expect("a type of death actions").0[at];
            if !deaths.contains(kind.index()) {
                continue;
            }
            let book = world.resource::<ActionBook>();
            let data = book.get(action).expect("a death action is in the book");
            if data
                .when
                .is_some_and(|when| !when.selects_tags(fallen.tags))
            {
                continue;
            }
            let reached = match &data.aim {
                Aim::Unit {
                    filters: filter, ..
                } => {
                    let view = ctx.view();
                    let Some(row) = killer.and_then(|killer| view.row(killer)) else {
                        continue;
                    };
                    if !filter.selects(view.relation(team, row.team), row.tags.tags) {
                        continue;
                    }
                    ActionTarget::Unit(row.id)
                }
                Aim::None => ActionTarget::None,
                Aim::Point { .. } | Aim::Direction => {
                    unreachable!("the load lets a death action aim at a unit or at nothing")
                }
            };
            let cast = ActionCast {
                action,
                rank: Rank::FIRST,
                caster: fallen.id,
                allegiance,
                package: data.package,
            };
            let cast = UnslottedCast { cast, reached, now };
            cast.run(batch, ctx);
            casts.push(cast);
        }
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use bevy_ecs::world::World;
    use campfire_declarations::ById;
    use campfire_declarations::internals::BookLoad;
    use campfire_values::{ActionId, Bits256, UnitType};

    use crate::death_actions::{DeathAction, DeathActions};

    impl DeathActions {
        /// Gives `unit_type` the death actions `actions`, in their order, each of every death
        /// kind, as a `combat.deaths` that names them does.
        pub fn give(world: &mut World, unit_type: UnitType, actions: &[ActionId]) {
            let deaths = actions.iter().map(|&action| DeathAction {
                action,
                deaths: Bits256::ALL,
            });
            let deaths = Self(deaths.collect());
            ById::<UnitType, Self>::amend(world, |_, book| book.set(unit_type, deaths));
        }
    }
}
