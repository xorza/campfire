use std::ops::ControlFlow;

use bevy_ecs::entity::Entity;
use bevy_ecs::query::Without;
use bevy_ecs::system::{Local, Query, Res, SystemState};
use bevy_ecs::world::World;
use campfire_actions::{ActionBook, ActionTarget, Targets, UnslottedCast};
use campfire_declarations::ById;
use campfire_script::{ActionCast, ScriptsWorld};
use campfire_sim::{MatchRate, Position, SimTick, StableId};
use campfire_units::{Body, Dead, Destination, Facing, Lifespan, MoveStep, Owner, UnitsNear};
use campfire_values::{
    ActionId, Allegiance, Motion, PackageIndex, Rank, TagSet, Team, UnitTags, UnitType,
};

use crate::crush_spec::CrushSpec;
use crate::topple_data::ToppleData;
use crate::toppled::Toppled;
use crate::walking::Walking;

/// What the pass reads to find the tick's crushes: the crushers, units that walk, with a body,
/// a team and a facing; the units they may drive over, that stand felled by none; the targets,
/// the grid of the bodies, and the books of the crushes, their actions and the topples.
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
            (&'static Facing, &'static Destination, &'static MoveStep),
            (Option<&'static UnitTags>, Option<&'static Owner>),
        ),
        Without<Dead>,
    >,
    Query<
        'static,
        'static,
        (
            Option<&'static Team>,
            Option<&'static UnitType>,
            Option<&'static UnitTags>,
            Option<&'static Body>,
        ),
        (Without<Dead>, Without<Toppled>),
    >,
    Targets<'static, 'static>,
    UnitsNear<'static>,
    (
        Res<'static, ById<UnitType, CrushSpec>>,
        Res<'static, ById<UnitType, ToppleData>>,
        Res<'static, ActionBook>,
    ),
);

/// A crush the tick found: the crusher, for its allegiance, the unit it drives over, and the
/// crush's action, of `package`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Crush {
    crusher: StableId,
    allegiance: Allegiance,
    crushed: StableId,
    action: ActionId,
    package: PackageIndex,
}

/// A fall the tick found: the crusher and its move step, the unit of a type that topples it
/// drives over, its entity, the way it falls, away from the crusher, and its topple.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Fall {
    crusher: StableId,
    step: MoveStep,
    felled: StableId,
    entity: Entity,
    away: Facing,
    topple: ToppleData,
}

/// The crushers' pass (04-capabilities/navigation.md, A crush is the crusher's action;
/// 04-capabilities/navigation.md, A type may topple).
#[derive(Debug)]
pub(crate) struct Crushing;

impl Crushing {
    /// Each crusher that walks, after the units collided, crushes each unit of its layer that
    /// its crush selects, by how its team regards the unit's and the unit's tags, whose center
    /// lies within its body, at most its radius from its center, and ahead of the way it faces,
    /// the dot of the two above 0: a living unit of the life pool takes its crush's action, and a
    /// unit of a type that topples falls away from it, its fall's tick now, and lies its
    /// topple's time, unless another felled it first, in stable-id order. The casts go by the
    /// crusher's stable id, then the crushed unit's, each in one call, the crusher acting and the
    /// unit reached, as a pickup's take runs.
    pub(crate) fn crush(
        world: &mut World,
        drive: &mut SystemState<Drive>,
        (mut crushes, mut falls): (Local<'_, Vec<Crush>>, Local<'_, Vec<Fall>>),
    ) {
        crushes.clear();
        falls.clear();
        let read = drive.get(world);
        let (crushers, others, targets, near, (specs, topples, actions)) =
            read.expect("a match of crushers holds their books");
        for (
            &id,
            position,
            &team,
            &unit_type,
            body,
            (&facing, destination, &step),
            (tags, owner),
        ) in &crushers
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
            let package = action.package;
            let allegiance = Allegiance {
                team,
                owner: owner.map(|owner| owner.player_slot()),
            };
            let at = position.get();
            near.current().visit_near(at, radius, |near| {
                let other = near.body.position;
                let Ok((Some(&theirs), their_type, their_tags, their_body)) = others.get(near.key)
                else {
                    return ControlFlow::Continue(());
                };
                let tags = their_tags.map_or(TagSet::NONE, |tags| tags.tags);
                let reached = near.id != id
                    && Body::layer_of(their_body) == body.layer()
                    && spec.crushes.selects(targets.relation(team, theirs), tags)
                    && at.within_ground(other, radius)
                    && way.along(at.ground_offset_bits(other)) > 0;
                if !reached {
                    return ControlFlow::Continue(());
                }
                match their_type.and_then(|&their_type| topples.get(their_type)) {
                    Some(&topple) => {
                        let away = Facing::along([other.x - at.x, other.z - at.z]);
                        falls.push(Fall {
                            crusher: id,
                            step,
                            felled: near.id,
                            entity: near.key,
                            away: away.expect("a unit ahead lies away from its crusher"),
                            topple,
                        });
                    }
                    None if targets.living_at(near.key).is_some() => crushes.push(Crush {
                        crusher: id,
                        allegiance,
                        crushed: near.id,
                        action: spec.action,
                        package,
                    }),
                    None => {}
                }
                ControlFlow::Continue(())
            });
        }
        let now = world.resource::<SimTick>().start();
        if !falls.is_empty() {
            // The first crusher by stable id fells a unit several reach.
            falls.sort_unstable_by_key(|fall| (fall.felled, fall.crusher));
            falls.dedup_by_key(|fall| fall.felled);
            let rate = *world.resource::<MatchRate>();
            for fall in &*falls {
                let lies = Lifespan::until(now.after(fall.topple.lies(rate)));
                let toppled = Toppled {
                    away: fall.away,
                    step: fall.step,
                    at: now,
                };
                world.entity_mut(fall.entity).insert((toppled, lies));
            }
        }
        if crushes.is_empty() {
            return;
        }
        crushes.sort_unstable_by_key(|crush| (crush.crusher, crush.crushed));
        world.script_batch(|batch| {
            let ctx = &batch.ctx().clone();
            for crush in &*crushes {
                let cast = ActionCast {
                    action: crush.action,
                    rank: Rank::FIRST,
                    caster: crush.crusher,
                    allegiance: crush.allegiance,
                    package: crush.package,
                };
                let reached = ActionTarget::Unit(crush.crushed);
                UnslottedCast { cast, reached, now }.run(batch, ctx);
            }
        });
    }
}
