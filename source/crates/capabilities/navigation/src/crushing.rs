use std::ops::ControlFlow;

use bevy_ecs::query::{With, Without};
use bevy_ecs::system::{Local, Query, Res, SystemState};
use bevy_ecs::world::World;
use campfire_actions::{ActionBook, ActionTarget, Targets, UnslottedCast};
use campfire_declarations::ById;
use campfire_script::{ActionCast, ScriptsWorld};
use campfire_sim::{Position, SimTick, StableId};
use campfire_units::{Body, Dead, Destination, Facing, MoveStep, Owner, UnitsNear};
use campfire_values::{ActionId, Allegiance, Motion, PackageIndex, Rank, Team, UnitTags, UnitType};

use crate::crush_spec::CrushSpec;
use crate::walking::Walking;

/// What the pass reads to find the tick's crushes: the crushers, units that walk, with a body,
/// a team and a facing; the bodies of the units they may drive over; the targets, the grid of the
/// bodies, and the books of the crushes and their actions.
type Drive = (
    Query<
        'static,
        'static,
        (
            &'static StableId,
            &'static Position,
            &'static Team,
            &'static UnitType,
            &'static Body,
            (&'static Facing, &'static Destination),
            (Option<&'static UnitTags>, Option<&'static Owner>),
        ),
        (With<MoveStep>, Without<Dead>),
    >,
    Query<'static, 'static, &'static Body>,
    Targets<'static, 'static>,
    UnitsNear<'static>,
    Res<'static, ById<UnitType, CrushSpec>>,
    Res<'static, ActionBook>,
);

/// A crush the tick found: the crusher, for its allegiance, the unit it drives over, and the
/// crush's action, of `package`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Crush {
    crusher: StableId,
    allegiance: Allegiance,
    crushed: StableId,
    action: CrushAction,
}

/// A crush's action and the package it is of.
#[derive(Debug, Clone, Copy)]
struct CrushAction {
    action: ActionId,
    package: PackageIndex,
}

/// The crushers' pass (crush-and-topple.md, A crush is the crusher's action).
#[derive(Debug)]
pub(crate) struct Crushing;

impl Crushing {
    /// Each crusher that walks, after the units collided, runs its crush's action at each living
    /// unit of its layer that its crush selects, by how its team regards the unit's and the
    /// unit's tags, whose center lies within its body, at most its radius from its center, and
    /// ahead of the way it faces, the dot of the two above 0. The casts go by the crusher's stable
    /// id, then the crushed unit's, each in one call, the crusher acting and the unit reached, as a
    /// pickup's take runs.
    pub(crate) fn crush(
        world: &mut World,
        drive: &mut SystemState<Drive>,
        mut crushes: Local<'_, Vec<Crush>>,
    ) {
        crushes.clear();
        let read = drive.get(world);
        let (crushers, bodies, targets, near, specs, actions) =
            read.expect("a match of crushers holds their books");
        for (&id, position, &team, &unit_type, body, (&facing, destination), (tags, owner)) in
            &crushers
        {
            let Some(spec) = specs.get(unit_type) else {
                continue;
            };
            let (Some(radius), Some(way)) = (body.radius(), Walking::way(facing)) else {
                continue;
            };
            if !Walking::walks(Some(destination), tags, Motion::Own) {
                continue;
            }
            let action = actions
                .get(spec.action)
                .expect("a crush's action is loaded");
            let action = CrushAction {
                action: spec.action,
                package: action.package,
            };
            let allegiance = Allegiance {
                team,
                owner: owner.map(|owner| owner.player_slot()),
            };
            let at = position.get();
            near.current().visit_near(at, radius, |near| {
                let Some(unit) = targets.living_at(near.key) else {
                    return ControlFlow::Continue(());
                };
                let layer = bodies
                    .get(near.key)
                    .is_ok_and(|other| other.layer() == body.layer());
                let ahead = way.along(at.ground_offset_bits(unit.position)) > 0;
                let within = at.within_ground(unit.position, radius);
                if unit.id != id
                    && layer
                    && spec
                        .crushes
                        .selects(targets.relation(team, unit.team), unit.tags)
                    && within
                    && ahead
                {
                    crushes.push(Crush {
                        crusher: id,
                        allegiance,
                        crushed: unit.id,
                        action,
                    });
                }
                ControlFlow::Continue(())
            });
        }
        if crushes.is_empty() {
            return;
        }
        crushes.sort_unstable_by_key(|crush| (crush.crusher, crush.crushed));
        let now = world.resource::<SimTick>().start();
        world.script_batch(|batch| {
            let ctx = &batch.ctx().clone();
            for crush in &*crushes {
                let cast = ActionCast {
                    action: crush.action.action,
                    rank: Rank::FIRST,
                    caster: crush.crusher,
                    allegiance: crush.allegiance,
                    package: crush.action.package,
                };
                let reached = ActionTarget::Unit(crush.crushed);
                UnslottedCast { cast, reached, now }.run(batch, ctx);
            }
        });
    }
}
