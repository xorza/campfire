use bevy::ecs::entity::Entity;
use bevy::ecs::query::{Added, Allow, With};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, Res, ResMut};
use bevy::math::Affine3A;
use bevy::transform::components::{GlobalTransform, Transform};
use campfire_projectiles::Projectile;
use campfire_sim::Unpredicted;
use campfire_values::UnitType;

use crate::view::drawing::Drawing;
use crate::view::effects::EffectsPlugin;
use crate::view::effects::effect_book::{EffectBook, ListId};
use crate::view::effects::effect_plays::EffectPlays;
use crate::view::effects::particle_run::{ParticleRun, SystemKey, SystemMove};
use crate::view::effects::stream_run::{StreamRun, StreamShot};
use crate::view::ground_heights::GroundHeights;

/// The systems that follow a drawing: each projectile's trail, and each system an effect started
/// on its object. A drawing's root is a handle: the pass that moves an entry each frame finds
/// its root gone and drops it, and a follower goes with its system too, so the followers are
/// bounded by the systems alive.
#[derive(Resource, Debug, Default)]
pub(super) struct DrawingFollows {
    flights: Vec<Flight>,
    followers: Vec<Follower>,
}

/// A projectile in flight: its drawing's root, the trail it carries, the list its end plays, and
/// where its drawing stood last, where it ends once its drawing goes.
#[derive(Debug)]
struct Flight {
    root: Entity,
    trail: Option<SystemKey>,
    end: Option<ListId>,
    at: Affine3A,
}

/// A system an effect started on its object, which follows the object's drawing until either
/// goes, at the place it started at in the root's frame: its list's offset from its source, or
/// the shot's barrel.
#[derive(Debug)]
struct Follower {
    system: SystemKey,
    root: Entity,
    in_root: Affine3A,
}

/// The projectiles drawn of late, of their types, drawings and projectiles.
type NewShots<'w, 's> = Query<
    'w,
    's,
    (&'static UnitType, &'static Drawing, &'static Projectile),
    (With<Projectile>, Added<Drawing>, Allow<Unpredicted>),
>;

impl DrawingFollows {
    /// Keeps the systems the last play of `run` started on its object following `root`, which
    /// stood at `root_at` as they started, each at its place in the root's frame, as Zero Hour's
    /// attached system keeps its offset on its object as the object moves and turns
    /// (`ParticleSystem::setPosition` beside `attachToObject`).
    pub(super) fn follow_last(&mut self, run: &ParticleRun, root: Entity, root_at: Affine3A) {
        let from_root = root_at.inverse();
        let attached = run.attached().iter();
        self.followers.extend(attached.filter_map(|&system| {
            let in_root = from_root * run.placement(system)?;
            Some(Follower {
                system,
                root,
                in_root,
            })
        }));
    }
}

impl EffectsPlugin {
    /// Starts each new projectile's trail on its drawing and adds it to its stream, moves each trail along with its
    /// projectile's drawing, and plays a projectile's end effect where its drawing stood last
    /// once it goes, its trail stopped. A drawing's root stands in the world, so its transform is
    /// its place already in the frame it is spawned, before its global transform is.
    pub(super) fn fly(
        (book, plays): (Res<'_, EffectBook>, Res<'_, EffectPlays>),
        (mut run, mut follows, mut streams): (
            ResMut<'_, ParticleRun>,
            ResMut<'_, DrawingFollows>,
            ResMut<'_, StreamRun>,
        ),
        heights: Option<Res<'_, GroundHeights>>,
        shots: NewShots<'_, '_>,
        roots: Query<'_, '_, &Transform>,
    ) {
        for (&unit_type, drawing, projectile) in &shots {
            let root = drawing.root();
            let (Some(plays), Ok(place)) = (plays.of_type(unit_type), roots.get(root)) else {
                continue;
            };
            if let Some(play) = plays.stream {
                streams.add(StreamShot {
                    root,
                    projectile,
                    play,
                });
            }
            if plays.trail.is_none() && plays.end.is_none() {
                continue;
            }
            let at = place.compute_affine();
            follows.flights.push(Flight {
                root,
                trail: plays.trail.map(|trail| run.start(&book, trail, at)),
                end: plays.end,
                at,
            });
        }
        let ground = Self::ground(heights.as_deref());
        follows.flights.retain_mut(|flight| {
            if let Ok(place) = roots.get(flight.root) {
                flight.at = place.compute_affine();
                if let Some(trail) = flight.trail {
                    run.place(trail, flight.at);
                }
                return true;
            }
            if let Some(trail) = flight.trail {
                run.destroy(trail);
            }
            if let Some(end) = flight.end {
                run.play(&book, end, flight.at, &ground);
            }
            false
        });
    }

    /// Moves each system an effect started on its object with the object's drawing, at its place
    /// in the drawing's frame, stops it once the drawing goes, and lets go of one that ended.
    pub(super) fn follow(
        mut follows: ResMut<'_, DrawingFollows>,
        mut run: ResMut<'_, ParticleRun>,
        places: Query<'_, '_, &GlobalTransform>,
    ) {
        follows.followers.retain(|follower| {
            let Ok(place) = places.get(follower.root) else {
                run.destroy(follower.system);
                return false;
            };
            run.place(follower.system, place.affine() * follower.in_root) == SystemMove::Moved
        });
    }
}

#[cfg(test)]
pub(super) mod reach_in {
    use bevy::math::Vec3;

    use super::*;

    impl DrawingFollows {
        /// The systems that follow a drawing on its object, and the projectiles in flight.
        pub(in crate::view::effects) fn counts(&self) -> [usize; 2] {
            [self.followers.len(), self.flights.len()]
        }

        /// Where each system that follows a drawing stands in `run`, of those alive.
        pub(in crate::view::effects) fn placed(&self, run: &ParticleRun) -> Vec<Vec3> {
            (self.followers.iter())
                .filter_map(|follower| run.placement(follower.system))
                .map(|placement| Vec3::from(placement.translation))
                .collect()
        }
    }
}
