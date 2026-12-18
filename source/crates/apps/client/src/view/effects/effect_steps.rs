use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::Allow;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Local, Query, Res, ResMut};
use bevy::math::{Quat, Vec2, Vec3};
use bevy::time::Time;
use bevy::transform::components::Transform;
use campfire_client_files::WreckGround;
use campfire_navigation::{DrivenOver, Turning};
use campfire_sim::{EntityIndex, Position, Unpredicted};
use campfire_units::Body;
use campfire_values::UnitType;

use crate::view::camera_rig::CameraRig;
use crate::view::drawing::DrawingOf;
use crate::view::effects::chassis_run::overlap::Overlap;
use crate::view::effects::chassis_run::{ChassisDrawn, ChassisRun, Ride};
use crate::view::effects::effect_book::EffectBook;
use crate::view::effects::effect_plays::EffectPlays;
use crate::view::effects::fall_run::{FallEvent, FallRun};
use crate::view::effects::particle_run::{FeltAt, ParticleRun};
use crate::view::effects::pulse_run::PulseRun;
use crate::view::effects::scorch_run::ScorchRun;
use crate::view::effects::step_clock::StepClock;
use crate::view::effects::tracer_run::TracerRun;
use crate::view::effects::type_way::TypeWay;
use crate::view::effects::wreck_run::WreckRun;
use crate::view::effects::{EffectsPlugin, WreckSpawns};
use crate::view::float_num::FloatNum;
use crate::view::glide::{FrameClocks, Glide};
use crate::view::ground_heights::GroundHeights;
use crate::view::shot_heading::ShotHeading;
use crate::view::view_clock::ViewClock;
use crate::view::view_shake::ViewShake;
use crate::view::wheel_pose::WheelPose;

/// The effects' steps: the time the frames owe them, and how the wrecks and the falls meet the
/// ground, as the effects file says.
#[derive(Resource, Debug)]
pub(super) struct EffectSteps {
    owed: StepClock,
    physics: WreckGround,
}

/// The units whose drawings' chassis follow them, by their roots: the way each turned and the
/// unit each drives over, and their places, bodies and types, by the index of the units.
type Riders<'w, 's> = (
    Query<'w, 's, &'static DrawingOf>,
    Query<'w, 's, (Option<&'static Turning>, Option<&'static DrivenOver>), Allow<Unpredicted>>,
    Query<'w, 's, (&'static Position, &'static Body, &'static UnitType), Allow<Unpredicted>>,
    Res<'w, EntityIndex>,
);

/// The runs a step writes: the particles, the wrecks, the falls, the chassis, the pulses, the
/// tracers and the scorches, none of a file of no scorch.
type StepRuns<'w> = (
    ResMut<'w, ParticleRun>,
    ResMut<'w, WreckRun>,
    ResMut<'w, FallRun>,
    ResMut<'w, ChassisRun>,
    (ResMut<'w, PulseRun>, ResMut<'w, TracerRun>),
    Option<ResMut<'w, ScorchRun>>,
);

/// Where a step's effects stand: the ground's heights, none on a map of none, the view's shake,
/// and the camera the shake falls off from, none in a view of no camera, which shakes none.
type StepView<'w> = (
    Option<Res<'w, GroundHeights>>,
    ResMut<'w, ViewShake>,
    Option<Res<'w, CameraRig>>,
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
    /// the falls, each hit and blow-up played where it happens, a blown up drawing gone, then the
    /// view's shake, the pulses and the tracers, of what the lists played shook, pulsed and shot,
    /// and the scorches they marked; then turns
    /// each drawing of a chassis by its rock and its pose past its heading, a shot's along its flight, a
    /// unit's by its yaw, lifts it by its pose's height over the place its glide gave it, and
    /// gives one whose look turns tires its wheels, and places each wreck piece and each falling
    /// drawing, between its last two steps (02-engine-core.md, Particles, wreck pieces and falls
    /// are drawn between their last two steps).
    pub(super) fn step(
        (time, clocks): (Res<'_, Time<ViewClock>>, FrameClocks<'_>),
        (book, plays, mut steps): (
            Res<'_, EffectBook>,
            Res<'_, EffectPlays>,
            ResMut<'_, EffectSteps>,
        ),
        (mut run, mut wrecks, mut falls, mut chassis, (mut pulses, mut tracers), mut scorches): StepRuns<
            '_,
        >,
        (heights, mut shake, rig): StepView<'_>,
        (mut places, glides, headings, mut wheel_poses, (drawings, riders, bodies, index)): (
            Query<'_, '_, &mut Transform>,
            Query<'_, '_, &Glide>,
            Query<'_, '_, &ShotHeading>,
            Query<'_, '_, &mut WheelPose>,
            Riders<'_, '_>,
        ),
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
            let unit = drawings.get(root).ok().map(|&DrawingOf(unit)| unit);
            let (turning, over) = unit
                .and_then(|unit| riders.get(unit).ok())
                .map_or((None, None), |(turning, over)| (turning.copied(), over));
            // The unit it drives over, of a body and a look that is ridden, by the places the
            // sim gives both (02-engine-core.md, A tread rides over what it drives over).
            let over = over.and_then(|&DrivenOver(over)| {
                let (at, crusher, _) = bodies.get(unit?).ok()?;
                let (place, body, &unit_type) = bodies.get(index.get(over?)?).ok()?;
                let ridden = plays.of_type(unit_type)?.ridden?;
                let toward = at.get().ground_offset(place.get());
                Some(Overlap {
                    toward: Vec3::new(toward.x.float(), 0.0, toward.z.float()),
                    radii: (crusher.shape().bound() + body.shape().bound()).float(),
                    ridden: ridden.over(body.height().float()),
                })
            });
            Some(Ride {
                yaw: spot.yaw,
                velocity: glide.velocity(frame),
                normal,
                turning: turning.unwrap_or_default(),
                over,
            })
        };
        let fall_of = |way: TypeWay| {
            let fall = plays.of_way(way).and_then(|way| way.fall.as_ref());
            fall.expect("a falling drawing's way falls")
        };
        let view = shake.bypass_change_detection();
        let offset = view.offset();
        for _ in 0..owed {
            chassis.step(step, ride);
            run.step(&book, &ground);
            wrecks.step(step, physics, &ground, &mut gone);
            falls.step(step, physics.gravity, &fall_of, &ground, &mut events);
            for event in events.drain(..) {
                let (moment, at) = match event {
                    FallEvent::Hit { way, at, .. } => (&fall_of(way).hit, at),
                    FallEvent::BlowUp { root, way, at } => {
                        gone.push(root);
                        (&fall_of(way).blow_up, at)
                    }
                };
                run.play_one(&book, &moment.lists, at, &ground);
                wrecks.throw_one(&moment.wrecks, at, &ground, |scene, place| {
                    spawns.spawn(scene, place)
                });
            }
            for FeltAt { list, at } in run.take_felt() {
                if let (Some(strength), Some(rig)) = (book.list_shake(list), &rig) {
                    view.add(strength, Vec2::new(at.x, at.z), rig.pivot());
                }
                for &pulse in book.list_pulses(list) {
                    pulses.start(pulse, at);
                }
                if let Some(scorches) = &mut scorches {
                    for &scorch in book.list_scorches(list) {
                        scorches.add(scorch, at);
                    }
                }
            }
            view.step();
            pulses.step();
            tracers.step();
        }
        if view.offset() != offset {
            shake.set_changed();
        }
        for entity in gone.drain(..) {
            spawns.commands.entity(entity).despawn();
        }
        let fraction = steps.fraction(step);
        for ChassisDrawn {
            root,
            pose,
            wheels,
            rock,
        } in chassis.poses(fraction)
        {
            if let (Some(wheels), Ok(mut held)) = (wheels, wheel_poses.get_mut(root)) {
                held.set_if_neq(wheels);
            }
            let (Ok(glide), Ok(mut place)) = (glides.get(root), places.get_mut(root)) else {
                continue;
            };
            let heading = headings.get(root).map_or_else(
                |_| Quat::from_rotation_y(glide.at(frame).yaw),
                |heading| heading.turn,
            );
            // Its rock turns it before its springs, as the game's instance matrix comes before
            // its physics in `Drawable::draw`.
            let rotation = heading * rock * pose.turn();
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
