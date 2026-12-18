use bevy_ecs::change_detection::{DetectChanges, DetectChangesMut, Ref};
use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Added, Changed, Has, Or, With, Without};
use bevy_ecs::system::{Commands, Query, Res};
use bevy_ecs::world::World;
use campfire_math::{Distance, Num, Vec3};
use campfire_sim::{Position, StableId};
use campfire_units::{Body, Dead, Life, MatchGround, MoveStep, UnitsWorld};

use crate::corridor::Corridor;
use crate::decked::Decked;
use crate::footing::Footing;
use crate::pathing_grid::PathingGrid;
use crate::route::{Route, RouteCursor, RouteRef};
use crate::trampler::Trampler;
use crate::walker::Walker;

/// What of a walker, beside its body, says its kind: whether it tramples, and its footing.
type WalkerKind = (Has<Trampler>, Option<&'static Footing>);

/// The passes of the walkers on the decks: a walker takes the layer of the leg it walks, stands at
/// its deck's height while it is on the deck layer, and goes back to its base where no deck holds
/// it up (04-capabilities/navigation.md, A walker takes its leg's layer;
/// 04-capabilities/navigation.md, A walker on a deck stands at its height).
#[derive(Debug)]
pub(crate) struct DeckWalking;

impl DeckWalking {
    /// Kills each living walker on the deck layer that a deck whose unit died this tick holds up,
    /// as a unit of no life dies, or its life drained, with no killer
    /// (04-capabilities/navigation.md, A deck falls with its unit).
    pub(crate) fn fall(
        mut commands: Commands<'_, '_>,
        (grid, ground): (Res<'_, PathingGrid>, Res<'_, MatchGround>),
        fallen: Query<'_, '_, (&Position, &Body), (Added<Dead>, With<Decked>)>,
        walkers: Query<
            '_,
            '_,
            (&StableId, &Position, &Body, WalkerKind, Has<Life>),
            (With<MoveStep>, Without<Dead>),
        >,
    ) {
        if fallen.is_empty() {
            return;
        }
        let layer = grid
            .decks()
            .expect("a match of decks has a deck layer")
            .layer;
        for (position, body) in &fallen {
            let deck = Decked::deck(&ground, position.get(), body);
            let holds_up = |reach, at: Vec3| {
                let corridor = Corridor {
                    deck: &deck,
                    grid: grid.grid(),
                    reach,
                };
                corridor.holds_up([at.x, at.z])
            };
            for (&id, at, walker, kind, life) in &walkers {
                let at = at.get();
                let reach = || Self::reach(&grid, walker, kind);
                if walker.layer() == layer && holds_up(reach(), at) {
                    commands.queue(move |world: &mut World| {
                        if life {
                            world.drain_life(id);
                        } else {
                            world.kill(id, None);
                        }
                    });
                }
            }
        }
    }

    /// Moves each walker whose cursor moved to the layer of the leg it now walks, as it passes a
    /// waypoint, and a walker of the decks' base that spawns where a deck lies onto the deck
    /// (04-capabilities/navigation.md, A goal over a deck is on it).
    pub(crate) fn take_layers(
        mut commands: Commands<'_, '_>,
        grid: Res<'_, PathingGrid>,
        walkers: Query<
            '_,
            '_,
            (Entity, &Body, &Position, Ref<'_, Route>, &RouteCursor),
            (Or<(Changed<RouteCursor>, Added<Route>)>, Without<Dead>),
        >,
    ) {
        let decks = grid.decks().expect("a match of decks has a deck layer");
        for (entity, &body, position, route, cursor) in &walkers {
            let taken = match RouteRef::new(&route, cursor).layer() {
                Some(next) => next,
                None if route.is_added() => decks.layer_at(body.layer(), position.get()),
                None => continue,
            };
            if taken != body.layer() {
                commands.entity(entity).insert(body.on(taken));
            }
        }
    }

    /// Stands each walker on the deck layer that moved or stepped onto it at its deck's height
    /// over the ground, and one that stepped back to the decks' base on the ground, as a body
    /// that spawns keeps the height it spawns at; one that no deck holds up goes back to the base,
    /// on the ground.
    pub(crate) fn stand(
        mut commands: Commands<'_, '_>,
        (ground, grid): (Res<'_, MatchGround>, Res<'_, PathingGrid>),
        mut walkers: Query<
            '_,
            '_,
            (Entity, Ref<'_, Body>, &mut Position, WalkerKind),
            (
                With<MoveStep>,
                Or<(Changed<Position>, Changed<Body>)>,
                Without<Dead>,
            ),
        >,
    ) {
        let layer = grid.decks().expect("a match of decks has a deck layer");
        for (entity, body, mut position, kind) in &mut walkers {
            let at = position.get();
            let height = if body.layer() == layer.layer {
                let reach = Self::reach(&grid, &body, kind);
                let deck = layer.height_at(grid.grid(), reach, [at.x, at.z]);
                if deck.is_none() {
                    commands.entity(entity).insert(body.on(layer.over));
                }
                let under = ground.point(Vec3::new(at.x, Num::ZERO, at.z)).y;
                deck.map_or(Num::ZERO, |deck| (deck - under).max(Num::ZERO))
            } else if body.is_changed() && !body.is_added() && body.layer() == layer.over {
                Num::ZERO
            } else {
                continue;
            };
            position.set_if_neq(Position::from(Vec3::new(at.x, height, at.z)));
        }
    }

    /// The reach on `grid` of the room of a walker of `body` that tramples or not, of a footing.
    fn reach(
        grid: &PathingGrid,
        body: &Body,
        (tramples, footing): (bool, Option<&Footing>),
    ) -> Distance {
        grid.reach(Walker::walking(Some(body), tramples, footing))
    }
}
