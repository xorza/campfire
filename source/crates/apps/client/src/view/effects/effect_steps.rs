use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::entity::Entity;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Local, Query, Res, ResMut};
use bevy::math::{Quat, Vec3};
use bevy::time::Time;
use bevy::transform::components::Transform;
use campfire_client_files::WreckGround;
use campfire_values::UnitType;

use crate::view::effects::chassis_run::{ChassisRun, Ride};
use crate::view::effects::effect_book::EffectBook;
use crate::view::effects::effect_plays::EffectPlays;
use crate::view::effects::fall_run::{FallEvent, FallRun};
use crate::view::effects::particle_run::ParticleRun;
use crate::view::effects::step_clock::StepClock;
use crate::view::effects::wreck_run::WreckRun;
use crate::view::effects::{EffectsPlugin, WreckSpawns};
use crate::view::glide::{FrameClocks, Glide};
use crate::view::ground_heights::GroundHeights;

/// The effects' steps: the time the frames owe them, and how the wrecks and the falls meet the
/// ground, as the effects file says.
#[derive(Resource, Debug)]
pub(super) struct EffectSteps {
    owed: StepClock,
    physics: WreckGround,
}

/// The runs a step writes: the particles, the wrecks, the falls and the chassis.
type StepRuns<'w> = (
    ResMut<'w, ParticleRun>,
    ResMut<'w, WreckRun>,
    ResMut<'w, FallRun>,
    ResMut<'w, ChassisRun>,
);

impl EffectSteps {
    pub(super) fn new(physics: WreckGround) -> Self {
        Self {
            owed: StepClock::default(),
            physics,
        }
    }

    /// The share of a step of `step` seconds the frames owe past the last whole step run, which
    /// what steps is drawn at between its last two.
    pub(super) fn fraction(&self, step: f32) -> f32 {
        self.owed.fraction(step)
    }
}

impl EffectsPlugin {
    /// Runs the steps the frame's time owes, each of the book's length, over the ground's
    /// heights, or level ground at 0 on a map of none: the chassis, the particles, the wrecks, and
    /// the falls, each hit and blow-up played where it happens, a blown up drawing gone; then turns
    /// each drawing of a chassis by its yaw and its pose and lifts it by its pose's height over
    /// the place its glide gave it, and places each wreck piece and each
    /// falling drawing, between its last two steps (02-engine-core.md, Particles, wreck pieces
    /// and falls are drawn between their last two steps).
    pub(super) fn step(
        (time, clocks): (Res<'_, Time>, FrameClocks<'_>),
        (book, plays, mut steps): (
            Res<'_, EffectBook>,
            Res<'_, EffectPlays>,
            ResMut<'_, EffectSteps>,
        ),
        (mut run, mut wrecks, mut falls, mut chassis): StepRuns<'_>,
        heights: Option<Res<'_, GroundHeights>>,
        (mut places, glides): (Query<'_, '_, &mut Transform>, Query<'_, '_, &Glide>),
        mut spawns: WreckSpawns<'_, '_>,
        (mut gone, mut events): (Local<'_, Vec<Entity>>, Local<'_, Vec<FallEvent>>),
    ) {
        let step = book.step();
        let physics = steps.physics;
        let owed = steps.owed.take(time.delta_secs_f64(), step);
        let ground = Self::ground(heights.as_deref());
        let frame = clocks.get();
        let ride = |root| {
            let glide = glides.get(root).ok()?;
            let spot = glide.at(frame);
            let normal = heights.as_deref().map_or(Vec3::Y, |heights| {
                heights.normal(spot.point.x, spot.point.z)
            });
            Some(Ride {
                yaw: spot.yaw,
                velocity: glide.velocity(frame),
                normal,
            })
        };
        let fall_of = |unit_type: UnitType| {
            let plays = plays.of_type(unit_type);
            let fall = plays.and_then(|plays| plays.fall.as_ref());
            fall.expect("a falling drawing's type falls")
        };
        for _ in 0..owed {
            chassis.step(step, ride);
            run.step(&book, &ground);
            wrecks.step(step, physics, &ground, &mut gone);
            falls.step(step, physics.gravity, &fall_of, &ground, &mut events);
            for event in events.drain(..) {
                let (moment, at) = match event {
                    FallEvent::Hit { unit_type, at, .. } => (&fall_of(unit_type).hit, at),
                    FallEvent::BlowUp {
                        root,
                        unit_type,
                        at,
                    } => {
                        gone.push(root);
                        (&fall_of(unit_type).blow_up, at)
                    }
                };
                run.play_one(&book, &moment.lists, at, &ground);
                wrecks.throw_one(&moment.wrecks, at, &ground, |scene, place| {
                    spawns.spawn(scene, place)
                });
            }
        }
        for entity in gone.drain(..) {
            spawns.commands.entity(entity).despawn();
        }
        let fraction = steps.fraction(step);
        for (root, pose) in chassis.poses(fraction) {
            let (Ok(glide), Ok(mut place)) = (glides.get(root), places.get_mut(root)) else {
                continue;
            };
            let rotation = Quat::from_rotation_y(glide.at(frame).yaw) * pose.turn();
            if place.rotation != rotation {
                place.rotation = rotation;
            }
            // Over the place its glide gave it this frame, which a lift moves every frame.
            if pose.height != 0.0 {
                place.translation.y += pose.height;
            }
        }
        for piece in wrecks.pieces() {
            if let Ok(mut place) = places.get_mut(piece.entity) {
                place.set_if_neq(piece.transform(fraction));
            }
        }
        for fall in falls.falls() {
            if let Ok(mut place) = places.get_mut(fall.root) {
                place.set_if_neq(fall.transform(fraction));
            }
        }
    }
}
