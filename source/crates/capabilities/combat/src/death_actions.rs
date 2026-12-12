use bevy_ecs::system::Local;
use bevy_ecs::world::World;
use campfire_actions::{
    ActionBook, ActionTarget, Aim, EffectListBook, ListCall, ListHook, ListsOf, OnResolve,
};
use campfire_common::{DeclaredName, Tick};
use campfire_declarations::{BookCx, BookError, BookPlace, ById, ByIdBuilder, PerId};
use campfire_names::UnknownName;
use campfire_script::{ActionCast, CallStart, Ctx, ScriptBatch, ScriptsWorld};
use campfire_sim::{EntityIndex, SimTick, StableId};
use campfire_units::{Deaths, Fallen};
use campfire_values::{ActionId, Allegiance, Named, Rank, UnitType};

use crate::combat_data::CombatData;

/// The actions of the kind `death` a unit type runs as its unit dies, in the order its
/// `combat.deaths` names them (crates.md, A death runs its type's death actions).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeathActions(Box<[ActionId]>);

impl PerId<UnitType> for DeathActions {
    const SCRIPTS_ONLY: bool = false;
}

/// A death of the tick, as the death actions read it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DeathRun {
    fallen: Fallen,
    killer: Option<StableId>,
}

impl DeathActions {
    /// The death actions of each unit type that stands with a `combat.deaths`, each an action of
    /// its package; an error for a name the package does not have.
    pub(crate) fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let actions = cx.book::<ActionBook>()?;
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            let Some(data) = unit.data.section::<CombatData>() else {
                continue;
            };
            if data.deaths.is_empty() {
                continue;
            }
            let action = |name: &DeclaredName| {
                actions
                    .names()
                    .named((unit.package, name.as_str()))
                    .ok_or_else(|| {
                        let unknown = UnknownName::new(ActionId::NAMES, name);
                        BookError::unknown(unit.package, BookPlace::UnitType(unit.place()), unknown)
                    })
            };
            let ids = data.deaths.iter().map(action).collect::<Result<_, _>>()?;
            book.set(unit.unit_type, Self(ids));
        }
        Ok(book.build())
    }

    /// Runs the death actions of the tick's deaths, death by death in the record's order, each
    /// action in its type's order, in one call each: the dead unit acting, for its allegiance as
    /// it died. An action whose `when` its tags as it died fail runs not; one that aims at a unit
    /// runs only at a killer its filter selects, by how the dead unit's team regards the
    /// killer's, alive or not, and reaches it; one that aims at nothing reaches nothing. A unit of
    /// no team runs none, as it has no allegiance to act for. A call that fails applies nothing
    /// and is recorded.
    pub(crate) fn run(world: &mut World, mut runs: Local<'_, Vec<DeathRun>>) {
        runs.clear();
        runs.extend(world.resource::<Deaths>().iter().map(|death| DeathRun {
            fallen: death.fallen,
            killer: death.killer,
        }));
        if runs.is_empty() {
            return;
        }
        let now = world.resource::<SimTick>().start();
        world.script_batch(|batch| {
            let ctx = &batch.ctx().clone();
            for &run in &*runs {
                Self::die(batch, ctx, now, run);
            }
        });
    }

    /// Runs the death actions of `run`'s unit.
    fn die(batch: &mut ScriptBatch<'_>, ctx: &Ctx, now: Tick, run: DeathRun) {
        let DeathRun { fallen, killer } = run;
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
            let action = deaths.get(unit_type).expect("a type of death actions").0[at];
            let book = world.resource::<ActionBook>();
            let data = book.get(action).expect("a death action is in the book");
            if data
                .when
                .is_some_and(|when| !when.selects_tags(fallen.tags))
            {
                continue;
            }
            let reached = match data.aim {
                Aim::Unit(filter) => {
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
            let package = data.package;
            let script = data.hook(ListHook::OnResolve.hook());
            let cast = ActionCast {
                action,
                rank: Rank::FIRST,
                caster: fallen.id,
                allegiance,
                package,
            };
            let start = CallStart::cast(cast, now);
            batch.answer(
                start,
                ListHook::OnResolve.hook(),
                Some(fallen.id),
                |batch| {
                    let call = ListCall {
                        of: ListsOf::Action(action, ListHook::OnResolve),
                        reached,
                    };
                    EffectListBook::queue(batch.world(), call, ctx)?;
                    let Some(script) = script else {
                        return Ok(());
                    };
                    let view = ctx.view();
                    let caster = view
                        .unit(fallen.id)
                        .expect("the view holds a unit that died");
                    let target = view.unit_value(reached.unit());
                    batch
                        .call::<OnResolve>(script, (ctx.clone(), caster, target))
                        .map(drop)
                },
            );
        }
    }
}
