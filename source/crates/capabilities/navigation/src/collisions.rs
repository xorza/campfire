use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Allow, Has, With, Without};
use bevy_ecs::system::{Local, Query, Res, ResMut};
use campfire_declarations::ById;
use campfire_players::OnMatch;
use campfire_sim::{EntityIndex, Keyed, Ordered, Position, StableId, Unpredicted};
use campfire_units::{
    Body, Dead, Destination, Facing, ForcedMove, Leaving, MoveStep, TrackedUnits,
};
use campfire_values::{Motion, Relations, TagSet, Team, UnitTags, UnitType};

use crate::body_index::BodyIndex;
use crate::broadphase::Broadphase;
use crate::collider::Collider;
use crate::collider::contact::{Contact, ContactBodies};
use crate::collision_work::CollisionWork;
use crate::crowd_book::CrowdBook;
use crate::crush_spec::{CrushSide, CrushSpec};
use crate::footing::Footing;
use crate::gait::{Gait, Stepping};
use crate::pathing_grid::PathingGrid;
use crate::route_budget::RouteBudget;
use crate::route_planner::{RoutePlanner, Walkable};
use crate::static_bodies::StaticBodies;
use crate::trampler::Trampler;
use crate::unit_navigation_data::UnitNavigationData;
use crate::unparted_pairs::UnpartedPairs;
use crate::walker::Walker;
use crate::walking::Walking;

/// The units of the static index, those a client only holds among them.
type StaticUnits = (<StaticBodies as TrackedUnits>::Filter, Allow<Unpredicted>);

/// The walkers' collision: the bodies that overlap parted, and none left in a static body.
#[derive(Debug)]
pub(crate) struct Collisions;

impl Collisions {
    /// Parts the living bodies of one layer that overlap, as `Collider::resolve` says: no body
    /// pushes another that it does not overlap, as walkers brake behind the units in their way
    /// (04-capabilities/navigation.md, A unit outside the cone neither blocks nor pushes). A body a
    /// forced move moves passes through the others, and parts from them once the move ends. Only a
    /// unit that can walk is moved, and one walking to a destination yields to one that stands, the
    /// one that went into the other first of all. The static bodies' contacts come from `statics`,
    /// which holds them as the stage starts. A predicting client also parts its own units from the
    /// units it holds as the server sent them that cannot walk, such as towers, which never move.
    /// Every other held unit is where the server last had it, behind the client's ticks, and may
    /// have started or stopped walking since, so the server alone parts the client's units from it.
    /// Every tick reads the bodies into `colliders`, finds their contacts with `broadphase`, and
    /// writes back the bodies a contact may have pushed, by their places in `pushed`, buffers it
    /// keeps: a body that may not be pushed, or that no contact names, stays where it stood. A
    /// walker the contacts leave in a static body stands at the nearest place it may, as
    /// `stand_clear` says. Two walkers of which one crushes the other, as `CrushSide::passes`
    /// says, pass through each other, and a walker passes through a static body it crushes
    /// (04-capabilities/navigation.md, A type may crush).
    pub(super) fn collide(
        mut units: Query<
            '_,
            '_,
            (
                Entity,
                &StableId,
                &Body,
                &mut Position,
                (
                    &UnitType,
                    Option<&Facing>,
                    Option<&Team>,
                    &mut Leaving,
                    (Has<Trampler>, Option<&Footing>),
                ),
                Option<&Destination>,
                Option<&UnitTags>,
                Has<Unpredicted>,
                Has<ForcedMove>,
            ),
            (With<MoveStep>, Without<Dead>, Allow<Unpredicted>),
        >,
        (statics, navigation, crowd, (mut unparted, mut work), crushers, relations): (
            Res<'_, BodyIndex>,
            Res<'_, ById<UnitType, UnitNavigationData>>,
            Res<'_, CrowdBook>,
            (ResMut<'_, UnpartedPairs>, ResMut<'_, CollisionWork>),
            Res<'_, ById<UnitType, CrushSpec>>,
            OnMatch<'_, '_, Relations>,
        ),
        (standing, index): (
            Query<'_, '_, (Has<ForcedMove>, Option<&Team>, Option<&UnitTags>), StaticUnits>,
            Res<'_, EntityIndex>,
        ),
        routes: (
            Option<Res<'_, PathingGrid>>,
            Option<(Res<'_, RoutePlanner>, ResMut<'_, RouteBudget>)>,
        ),
        (mut colliders, mut broadphase, (mut pushed, mut leavers), mut among, mut order): (
            Local<'_, Vec<Collider>>,
            Local<'_, Broadphase>,
            (Local<'_, Vec<usize>>, Local<'_, Vec<usize>>),
            Local<'_, Vec<bool>>,
            Local<'_, Ordered>,
        ),
        (mut sides, mut crushing, mut beside): (
            Local<'_, Vec<CrushSide>>,
            Local<'_, Vec<bool>>,
            Local<'_, Vec<bool>>,
        ),
    ) {
        // The walkers go by stable id, their keys sorted and not the colliders, each several
        // times a key's size.
        let walkers = units
            .iter()
            .filter(|&(.., held, forced)| !(forced || held))
            .map(|(entity, &id, ..)| Keyed { id, entity });
        colliders.clear();
        sides.clear();
        leavers.clear();
        let grid = routes.0.as_deref();
        let sorted = order.sort(walkers).iter().enumerate();
        colliders.extend(sorted.map(|(at, &Keyed { id, entity })| {
            let (
                _,
                _,
                body,
                position,
                (&unit_type, facing, team, leaving, (tramples, footing)),
                destination,
                tags,
                ..,
            ) = units.get(entity).expect("a walker read this tick");
            let &UnitNavigationData { gait, weight, .. } =
                UnitNavigationData::of(&navigation, unit_type);
            if leaving.walks_out() || leaving.container().is_some() {
                leavers.push(at);
            }
            sides.push(CrushSide {
                team: team.copied(),
                crush: crushers.get(unit_type).map(|crush| crush.crushes),
                tags: tags.map_or(TagSet::NONE, |tags| tags.tags),
                walks: Walking::walks(destination, tags, Motion::Own),
            });
            let radius = body.radius().expect("a walker's body is a circle");
            // A unit of no kind of the grid's, whose type its book holds no walker for, meets the
            // static bodies by its radius.
            let walker = Walker::walking(Some(body), tramples, footing);
            let room = grid.map_or(radius, |grid| grid.reach(walker).get());
            Collider {
                id,
                entity,
                point: position.get(),
                radius,
                room,
                layers: PathingGrid::body_layers(grid, body, position.get()),
                group: grid.map_or_else(|| body.layer(), |grid| grid.base_of(body.layer())),
                tramples,
                surfaces: walker.surfaces,
                walking: Walking::walks(destination, tags, Motion::Own),
                passing: crowd.passes(body.layer(), tags),
                weight,
                way: facing
                    .filter(|_| gait == Gait::Drive)
                    .and_then(|&facing| Walking::way(facing)),
                team: team.copied(),
                leaving: leaving.walks_out(),
                ignores: destination
                    .and_then(|destination| destination.unit())
                    .or_else(|| leaving.container()),
                going: facing
                    .filter(|_| Walking::walks(destination, tags, Motion::Own))
                    .and_then(|&facing| Walking::way(facing)),
                stepping: facing.map_or(Stepping::NONE, |&facing| {
                    crowd.crossing.stepping(gait, facing)
                }),
                pinned: false,
            }
        }));
        debug_assert_eq!(
            standing.iter().filter(|&(forced, ..)| !forced).count(),
            statics.len(),
            "the static index holds the static bodies as the stage starts"
        );
        let contacts = broadphase.contacts(&colliders, &statics);
        work.found(contacts.len());
        let relations = relations.get();
        crushing.clear();
        crushing.extend(contacts.iter().map(|contact| match contact.bodies {
            ContactBodies::Walkers { first, second } => {
                sides[first].passes(sides[second], &relations)
            }
            ContactBodies::Static { walker, body } => {
                let side = sides[walker];
                side.crush.is_some() && {
                    let entity = index.get(body.id).expect("a static body is a unit");
                    let (_, team, tags) = standing.get(entity).expect("a static body stands");
                    let tags = tags.map_or(TagSet::NONE, |tags| tags.tags);
                    side.crushes(CrushSide::crushed(team.copied(), tags), &relations)
                }
            }
        }));
        unparted.set(Collider::resolve(&mut colliders, contacts, &crushing));
        if let (Some(grid), Some((planner, mut budget))) = routes {
            let routes = (&*grid, &*planner, &mut *budget);
            Self::stand_clear(&mut colliders, contacts, &statics, routes);
        }
        pushed.clear();
        pushed.extend(contacts.iter().flat_map(Contact::walkers));
        pushed.sort_unstable();
        pushed.dedup();
        for &index in &*pushed {
            let collider = &colliders[index];
            let (_, _, _, mut position, ..) = units
                .get_mut(collider.entity)
                .expect("a body read this tick");
            let parted = collider.point;
            position.set_if_neq(Position::from(parted));
        }
        // A walker that leaves its producer and overlaps none of its team has cleared them, and one
        // that stands has left, so collision parts it from them from the next tick
        // (04-capabilities/navigation.md, A new unit leaves its exit); a rider and the container
        // that let it out part once their bodies no longer overlap
        // (04-capabilities/navigation.md, A container stands still for the riders it lets out).
        Collider::passing_through(&colliders, contacts, &mut among);
        Collider::beside_ignored(&colliders, &statics, &mut beside);
        for &at in &*leavers {
            let collider = &colliders[at];
            let (_, _, _, _, (_, _, _, mut leaving, _), ..) = units
                .get_mut(collider.entity)
                .expect("a body read this tick");
            let parted = !(beside[at] && collider.ignores == leaving.container());
            Leaving::end(&mut leaving, among[at] && collider.walking, parted);
        }
    }

    /// Puts each walker of a static contact that the contacts left overlapping a static body, as
    /// one wedged between two closer than its body is wide, which each contact pushes into the
    /// other, at the nearest place it may stand on `grid`, as a static body that spawns on a walker
    /// moves it, so no walker stays in a static body (04-capabilities/navigation.md, A walker never
    /// stays in a static body).
    fn stand_clear(
        colliders: &mut [Collider],
        contacts: &[Contact],
        statics: &BodyIndex,
        (grid, planner, budget): (&PathingGrid, &RoutePlanner, &mut RouteBudget),
    ) {
        for contact in contacts {
            let ContactBodies::Static { walker, .. } = contact.bodies else {
                continue;
            };
            let collider = &mut colliders[walker];
            if !collider.in_static(statics) {
                continue;
            }
            let walkable = Walkable::of(grid.clearance(collider.walker()), statics);
            if let Some(place) = budget.take(planner.stand_at(walkable, collider.point)) {
                collider.point = place;
            }
            debug_assert!(
                !collider.in_static(statics),
                "the walker {:?} stays in a static body at {:?}",
                collider.id,
                collider.point,
            );
        }
    }
}
