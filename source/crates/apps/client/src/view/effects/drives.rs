use bevy::ecs::query::{Added, Allow};
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::time::Time;
use bevy::transform::components::Transform;
use campfire_sim::Unpredicted;
use campfire_values::UnitType;

use crate::view::drawing::Drawing;
use crate::view::effects::EffectsPlugin;
use crate::view::effects::chassis_run::{ChassisPlay, ChassisPose, ChassisRun};
use crate::view::effects::effect_book::EffectBook;
use crate::view::effects::effect_plays::EffectPlays;
use crate::view::effects::particle_run::ParticleRun;
use crate::view::effects::track_run::TrackRun;
use crate::view::effects::tread_run::{Driven, TreadRun};
use crate::view::glide::{FrameClocks, Glide};
use crate::view::ground_heights::GroundHeights;
use crate::view::view_clock::ViewClock;
use crate::view::wheel_pose::WheelPose;

/// The units and the projectiles drawn of late, of their types and drawings.
type NewDrawings<'w, 's> =
    Query<'w, 's, (&'static UnitType, &'static Drawing), (Added<Drawing>, Allow<Unpredicted>)>;

/// The runs a drive writes: the particles, the treads, the tracks and the chassis.
type DriveRuns<'w> = (
    ResMut<'w, ParticleRun>,
    ResMut<'w, TreadRun>,
    ResMut<'w, TrackRun>,
    ResMut<'w, ChassisRun>,
);

impl EffectsPlugin {
    /// Gives each new drawing of a type whose treads play their systems and their track, and of a
    /// type of a chassis its chassis, its wheels too of a chassis on springs whose look turns
    /// tires, then runs, scales or stops each drawing's tread systems by its speed and lays its
    /// track as it moves, each of a drawing gone going (12-client.md, A tread throws dust
    /// while it drives; 12-client.md, A tread lays track marks; 12-client.md, A chassis
    /// follows the ground on springs; 12-client.md, Tires need a chassis). A drawing's root
    /// stands in the world, so its transform is its place already in the frame it is spawned.
    pub(super) fn drive(
        (book, plays): (Res<'_, EffectBook>, Res<'_, EffectPlays>),
        (mut run, mut treads, mut tracks, mut chassis): DriveRuns<'_>,
        (time, clocks, heights): (
            Res<'_, Time<ViewClock>>,
            FrameClocks<'_>,
            Option<Res<'_, GroundHeights>>,
        ),
        drawn: NewDrawings<'_, '_>,
        roots: Query<'_, '_, (&Transform, &Glide)>,
        mut commands: Commands<'_, '_>,
    ) {
        let now = time.elapsed();
        let clock = clocks.get();
        for (&unit_type, drawing) in &drawn {
            let root = drawing.root();
            let (Some(plays), Ok((place, glide))) = (plays.of_type(unit_type), roots.get(root))
            else {
                continue;
            };
            if let Some(play) = plays.chassis {
                chassis.add(root, play, glide.velocity(clock));
                let mut drawn = commands.entity(root);
                drawn.insert(ChassisPose::default());
                if plays.tires && matches!(play, ChassisPlay::Sprung(_)) {
                    drawn.insert(WheelPose::default());
                }
            }
            let Some(tread) = &plays.tread else {
                continue;
            };
            if !tread.systems.is_empty() {
                let at = place.compute_affine();
                treads.add(
                    root,
                    tread.systems.iter().map(|&id| run.start(&book, id, at)),
                );
            }
            if let Some(track) = tread.track {
                tracks.bind(root, track.group, track.width);
            }
        }
        treads.drive(&mut run, |root| {
            let (place, glide) = roots.get(root).ok()?;
            Some(Driven {
                at: place.compute_affine(),
                velocity: glide.velocity(clock),
            })
        });
        let ground = Self::ground(heights.as_deref());
        tracks.lay(now, &ground, |root| {
            roots.get(root).ok().map(|(place, _)| place.translation)
        });
    }
}
