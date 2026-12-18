use std::ops::ControlFlow;

use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::Without;
use bevy_ecs::system::{Local, Query, Res, SystemState};
use bevy_ecs::world::World;
use campfire_actions::{ActionBook, ActionTarget, Targets, UnslottedCast};
use campfire_declarations::ById;
use campfire_geometry::Placed;
use campfire_math::Num;
use campfire_script::{ActionCast, ScriptsWorld};
use campfire_sim::{MatchRate, Position, SimTick, StableId};
use campfire_units::{Body, Dead, Destination, Facing, Lifespan, MoveStep, Owner, UnitsNear};
use campfire_values::{
    ActionId, Allegiance, Motion, PackageIndex, Rank, TagSet, Team, UnitTags, UnitType,
};

use crate::crush_spec::CrushSpec;
use crate::driven_over::DrivenOver;
use crate::pathing_grid::PathingGrid;
use crate::topple_data::ToppleData;
use crate::toppled::Toppled;
use crate::walking::Walking;

/// What the pass reads to find the tick's crushes: the crushers, units that walk, with a body,
/// a team and a facing; the units they may drive over, that stand felled by none, and their
/// facings; the targets, the grid of the bodies, and the books of the crushes, their actions and
/// the topples.
type Drive = (
    Query<
        'static,
        'static,
        (
            (Entity, &'static StableId),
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
            (Option<&'static Body>, Option<&'static Facing>),
        ),
        (Without<Dead>, Without<Toppled>),
    >,
    Targets<'static, 'static>,
    UnitsNear<'static>,
    (
        Res<'static, ById<UnitType, CrushSpec>>,
        Res<'static, ById<UnitType, ToppleData>>,
        Res<'static, ActionBook>,
        Option<Res<'static, PathingGrid>>,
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
/// drives over, its entity, the way it falls, away from the crusher or to its nearer side, and
/// its topple.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Fall {
    crusher: StableId,
    step: MoveStep,
    felled: StableId,
    entity: Entity,
    away: Facing,
    topple: ToppleData,
}

/// The unit a crusher drives over, as the tick found it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Over {
    crusher: Entity,
    over: DrivenOver,
}

/// The crushers' pass (04-capabilities/navigation.md, A crush is the crusher's action;
/// 04-capabilities/navigation.md, A type may topple; 04-capabilities/navigation.md, A topple of a
/// body starts at its touch; 04-capabilities/navigation.md, A crusher's overlap is a part).
#[derive(Debug)]
pub(crate) struct Crushing;

impl Crushing {
    /// Each crusher that walks, after the units collided, crushes each unit it meets on a layer
    /// that its crush selects, by how its team regards the unit's and the unit's tags, that it
    /// reaches. A unit of a type that topples it reaches once their bodies overlap, or, of no body,
    /// once its center lies within the crusher's body, and falls away from it, or to the nearer of
    /// its sides, its fall's tick now, and lies its topple's time, unless another felled it first,
    /// in stable-id order. Any other unit it reaches once its center lies within its body, at most
    /// its radius from its center, and ahead of the way it faces, the dot of the two above 0, and a
    /// living one of the life pool takes its crush's action. The casts go by the crusher's stable
    /// id, then the crushed unit's, each in one call, the crusher acting and the unit reached, as a
    /// pickup's take runs. Each crusher drives over the unit, of a body and a type that does not
    /// topple, that its crush selects and its body overlaps, the nearest, then of the lower stable
    /// id; a crusher that does not walk over none.
    pub(crate) fn crush(
        world: &mut World,
        drive: &mut SystemState<Drive>,
        (mut crushes, mut falls, mut overs): (
            Local<'_, Vec<Crush>>,
            Local<'_, Vec<Fall>>,
            Local<'_, Vec<Over>>,
        ),
    ) {
        crushes.clear();
        falls.clear();
        overs.clear();
        let read = drive.get(world);
        let (crushers, others, targets, near, (specs, topples, actions, grid)) =
            read.expect("a match of crushers holds their books");
        let grid = grid.as_deref();
        for (
            (entity, &id),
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
            // The unit it drives over, by its ground distance squared in bits.
            let mut over: Option<(i128, StableId)> = None;
            let walks = Walking::walks(Some(destination), tags, Motion::Own);
            let (Some(radius), Some(way), true) = (body.radius(), Walking::way(facing), walks)
            else {
                overs.push(Over {
                    crusher: entity,
                    over: DrivenOver(None),
                });
                continue;
            };
            let action = actions
                .get(spec.action)
                .expect("a crush's action is loaded");
            let package = action.package;
            let allegiance = Allegiance {
                team,
                owner: owner.map(|owner| owner.player_slot()),
            };
            let at = position.get();
            let own = Placed::new(at, body.shape());
            let layers = PathingGrid::body_layers(grid, body, at);
            near.current().visit_near(at, radius, |near| {
                let other = near.body.position;
                let Ok((Some(&theirs), their_type, their_tags, (their_body, their_facing))) =
                    others.get(near.key)
                else {
                    return ControlFlow::Continue(());
                };
                let tags = their_tags.map_or(TagSet::NONE, |tags| tags.tags);
                let theirs_on = their_body.map_or_else(
                    || Body::layer_of(None).into(),
                    |their_body| PathingGrid::body_layers(grid, their_body, other),
                );
                let selected = near.id != id
                    && layers.meets(theirs_on)
                    && spec.crushes.selects(targets.relation(team, theirs), tags);
                if !selected {
                    return ControlFlow::Continue(());
                }
                let ahead = || {
                    at.within_ground(other, radius) && way.along(at.ground_offset_bits(other)) > 0
                };
                if let Some(&topple) = their_type.and_then(|&their_type| topples.get(their_type)) {
                    let touched = match their_body {
                        Some(_) => near.body.overlaps(own),
                        None => ahead(),
                    };
                    if !touched {
                        return ControlFlow::Continue(());
                    }
                    // A body it overlaps may hold its center, where the way from it is its
                    // own.
                    let away = Facing::along([other.x - at.x, other.z - at.z]).unwrap_or(facing);
                    let faces = their_facing.copied().unwrap_or(Facing::of(Num::ZERO));
                    falls.push(Fall {
                        crusher: id,
                        step,
                        felled: near.id,
                        entity: near.key,
                        away: topple.fall(away, faces),
                        topple,
                    });
                } else {
                    if their_body.is_some() && near.body.overlaps(own) {
                        let [x, z] = at.ground_offset_bits(other);
                        let nearer = (x * x + z * z, near.id);
                        if over.is_none_or(|over| nearer < over) {
                            over = Some(nearer);
                        }
                    }
                    if ahead() && targets.living_at(near.key).is_some() {
                        crushes.push(Crush {
                            crusher: id,
                            allegiance,
                            crushed: near.id,
                            action: spec.action,
                            package,
                        });
                    }
                }
                ControlFlow::Continue(())
            });
            overs.push(Over {
                crusher: entity,
                over: DrivenOver(over.map(|(_, unit)| unit)),
            });
        }
        for over in &*overs {
            let mut driven = world
                .get_mut::<DrivenOver>(over.crusher)
                .expect("a crusher holds the unit it drives over");
            driven.set_if_neq(over.over);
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
