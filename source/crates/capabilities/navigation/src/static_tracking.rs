use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Has, With, Without};
use bevy_ecs::resource::Resource;
use bevy_ecs::system::{Local, Query, Res, ResMut, SystemId};
use campfire_common::Tick;
use campfire_declarations::OneShot;
use campfire_sim::{DueIndex, SimTick, StableId, UnitDues};
use campfire_units::{Body, Dead, Destination, Layer, MatchGround, Tracking, WalkGoal};

use crate::body_index::{BodyIndex, IndexedBody};
use crate::deck::Deck;
use crate::decked::Decked;
use crate::footing::Footing;
use crate::path_walker::PathWalker;
use crate::pathing_grid::PathingGrid;
use crate::progress::Progress;
use crate::route::{Route, RouteAsk, RouteMut};
use crate::static_bodies::StaticBodies;
use crate::trampled::Trampled;
use crate::trampler::Trampler;
use crate::unit_deck::{DeckChange, UnitDeck};
use crate::walker::Walker;

/// The static bodies the static index and the pathing grid hold, and the walkers' routes they
/// change.
#[derive(Debug)]
pub(crate) struct StaticTracking;

/// What a change of the static bodies did that the walkers' routes follow: the pathing grid and
/// the static index as they took the change, what the units' decks did, and the deck layer, if any.
#[derive(Debug, Clone, Copy)]
struct Follow<'a> {
    grid: &'a PathingGrid,
    statics: &'a BodyIndex,
    decks: DeckChange,
    deck_layer: Option<Layer>,
}

/// The tracking of the static bodies as a system of its own, which a spawn runs out of the
/// schedule, as `Navigation::make_room` does.
#[derive(Resource, Debug, Clone, Copy)]
pub struct StaticTrackingRun(pub(super) SystemId);

impl OneShot for StaticTrackingRun {
    type In = ();
    type Out = ();

    fn new(id: SystemId) -> Self {
        Self(id)
    }
}

/// The parts of a living walker whose route a change of the static bodies may ask again.
type RoutedWalkers<'w, 's> = Query<
    'w,
    's,
    (
        (Entity, &'static StableId),
        &'static mut Destination,
        RouteMut,
        &'static mut Progress,
        (
            Option<&'static Body>,
            Has<Trampler>,
            Option<&'static Footing>,
        ),
        Option<&'static PathWalker>,
    ),
    Without<Dead>,
>;

impl StaticTracking {
    /// Gives the static index and the pathing grid the static bodies: the living units that cannot
    /// walk, those the client only holds among them. It runs as each tick starts, so a new or a
    /// restored match fills them; again as Collide starts, so collision parts walkers from the
    /// static bodies as they stand then; as a box spawns, so the walkers it moves out land clear
    /// of it; and once the tick's last stage is done, so the index holds the bodies as they stand
    /// at each boundary. A run whose tracker finds the static bodies as the last run took them
    /// ends there; every other run reads them into `taken`, a buffer it keeps, and applies their
    /// change to the walkers' routes, as `follow_statics` says. A new index's first fill changes
    /// no route: its bodies stood there before it, as after a restore or a late join.
    pub(super) fn track_static_bodies(
        tick: Res<'_, SimTick>,
        mut index: ResMut<'_, BodyIndex>,
        grid: Option<ResMut<'_, PathingGrid>>,
        mut statics: Tracking<'_, '_, StaticBodies>,
        mut walkers: RoutedWalkers<'_, '_>,
        (mut taken, mut asks): (Local<'_, Vec<IndexedBody>>, ResMut<'_, DueIndex<Route>>),
        (ground, decked, trampled, mut decks): (
            Res<'_, MatchGround>,
            Query<'_, '_, (), With<Decked>>,
            Query<'_, '_, (), With<Trampled>>,
            Local<'_, Vec<UnitDeck>>,
        ),
    ) {
        if !statics.is_stale() {
            return;
        }
        taken.clear();
        decks.clear();
        for unit in statics.units() {
            let body = unit.body.expect("a static body has its body");
            let trampled = trampled.contains(unit.entity);
            taken.push(IndexedBody::of(unit.id, unit.position, body, trampled));
            if decked.contains(unit.entity) {
                let deck = Deck::of_unit(&ground, unit.position, body);
                decks.push(UnitDeck { id: unit.id, deck });
            }
        }
        statics.took(taken.len());
        taken.sort_unstable_by_key(|body| body.id);
        decks.sort_unstable_by_key(|deck| deck.id);
        let filled = index.is_filled();
        if !index.update(&taken) {
            return;
        }
        let Some(mut grid) = grid else {
            return;
        };
        grid.update(&index);
        let change = grid.set_unit_decks(&decks);
        if filled {
            let deck_layer = grid.decks().map(|decks| decks.layer);
            let follow = Follow {
                grid: &grid,
                statics: &index,
                decks: change,
                deck_layer,
            };
            Self::follow_statics(tick.start(), follow, &mut walkers, &mut asks);
        }
    }

    /// Follows the last update of `statics`, on a pathing grid, in `now`: a walker whose route a
    /// static body it put in blocks, one of its layer that comes closer to a leg of the route
    /// than the walker's room's reach, asks for its route again, as does one whose route walks the
    /// deck layer ahead after a deck closed; after it took a body away or opened a deck, so does
    /// one whose route ends short of its goal, and one that arrived short of it walks there again.
    /// A route reads its own legs, from where the leg to its next waypoint began, so the outcome
    /// holds wherever its walker stands. One with an ask waiting keeps it. A walker that asks
    /// forgets its progress; one on its path asks as one of its spawn group's party.
    fn follow_statics(
        now: Tick,
        follow: Follow<'_>,
        walkers: &mut RoutedWalkers<'_, '_>,
        asks: &mut DueIndex<Route>,
    ) {
        let Follow {
            grid,
            statics,
            decks,
            deck_layer,
        } = follow;
        let opened = !statics.removed().is_empty() || decks.opened;
        let added = !statics.added().is_empty();
        for (
            (entity, &id),
            mut destination,
            mut route,
            mut progress,
            (body, tramples, footing),
            path,
        ) in walkers.iter_mut()
        {
            let dues = &mut UnitDues::new(asks, id, entity);
            let ask = |goal: WalkGoal| RouteAsk {
                goal,
                tick: now,
                party: path.and_then(|path| path.party(goal.at())),
            };
            match destination.goal() {
                None if opened && route.read().is_arrived_short() => {
                    let goal = route.goal().expect("a route that arrived short has a goal");
                    Destination::route_to(&mut destination, Some(goal));
                    route.ask(ask(WalkGoal::Point(goal)), &mut progress, dues);
                }
                Some(goal) if route.walk_goal() == Some(goal) && route.asked().is_none() => {
                    let walker = grid.clearance(Walker::walking(body, tramples, footing));
                    let walker = walker.statics_walker();
                    let fell = decks.closed
                        && deck_layer.is_some_and(|layer| route.read().walks_layer(layer));
                    let blocked = fell
                        || added
                            && route
                                .read()
                                .legs()
                                .any(|leg| statics.added_blocks(leg, walker));
                    if blocked || (opened && !route.is_reached()) {
                        route.ask_keeping(ask(goal), dues);
                    }
                }
                _ => {}
            }
        }
    }
}
