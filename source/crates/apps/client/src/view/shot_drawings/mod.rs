use bevy::camera::visibility::Visibility;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::{Allow, Changed, Has, With, Without};
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::transform::components::Transform;
use campfire_host::ReceivedTick;
use campfire_projectiles::Projectile;
use campfire_sim::{Position, Unpredicted};
use campfire_units::Variation;
use campfire_values::UnitType;

use crate::view::drawing::{Drawing, DrawingOf};
use crate::view::effects::chassis_run::Tilts;
use crate::view::glide::state_track::StateStop;
use crate::view::glide::{Follows, FrameClocks, Glide, Spot};
use crate::view::map_metric::{self, Lifts};
use crate::view::shot_dress::ShotDress;
use crate::view::shot_heading::ShotHeading;
use crate::view::shot_stand_ins::ShotStandIns;

/// Draws each projectile: its drawing as the client receives it, dressed as `ShotDress` dresses
/// it, and its models' turn along its flight.
#[derive(Debug)]
pub(crate) struct ShotDrawings;

/// The projectiles not drawn yet: each entity with its projectile, where it is, its type, its
/// variation, and whether the client only receives it.
type NewShots<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Projectile,
        &'static Position,
        &'static UnitType,
        Option<&'static Variation>,
        Has<Unpredicted>,
    ),
    (Without<Drawing>, Allow<Unpredicted>),
>;

/// The drawn projectiles whose sim place changed.
type MovedShots<'w, 's> = Query<
    'w,
    's,
    (&'static Position, &'static Drawing),
    (With<Projectile>, Changed<Position>, Allow<Unpredicted>),
>;

impl ShotDrawings {
    /// Gives each projectile the client received a drawing at its place, its height included,
    /// which glides as a unit's drawing does, dressed as `ShotDress` dresses it; one a stand-in
    /// stood for starts at the stand-in's place and turn, which it glides from at the instant
    /// shown to its first state, and the stand-in goes (02-engine-core.md, A predicted shot draws
    /// a stand-in; 02-engine-core.md, A received unit is drawn on the interpolation timeline).
    pub(super) fn draw_new(
        shots: NewShots<'_, '_>,
        mut dress: ShotDress<'_>,
        (mut stand_ins, state_tick, places): (
            ResMut<'_, ShotStandIns>,
            Res<'_, ReceivedTick>,
            Query<'_, '_, &Transform>,
        ),
        (lifts, clocks): (Lifts<'_>, FrameClocks<'_>),
        mut commands: Commands<'_, '_>,
    ) {
        let heights = lifts.get();
        for (shot, projectile, &position, &unit_type, variation, received) in &shots {
            let Some(follows) = Follows::of(received, *state_tick) else {
                continue;
            };
            let at = map_metric::ground(position, heights);
            let spot = Spot {
                point: at,
                yaw: 0.0,
            };
            let mut glide = Glide::rest(spot, follows);
            let mut transform = Transform::from_translation(at);
            let stand_in = state_tick
                .get()
                .and_then(|tick| stand_ins.take(projectile.source(), unit_type, tick));
            if let Some(stand_in) = stand_in {
                if let Ok(&stood) = places.get(stand_in) {
                    transform = stood;
                    if let Follows::Receipts(tick) = follows {
                        let from = Spot {
                            point: stood.translation,
                            yaw: 0.0,
                        };
                        glide = Glide::handed(from, StateStop { tick, spot }, clocks.get());
                    }
                }
                commands.entity(stand_in).despawn();
            }
            let mut root =
                commands.spawn((DrawingOf(shot), transform, Visibility::default(), glide));
            if dress.dress(&mut root, unit_type, variation.copied()) {
                root.insert(ShotHeading {
                    from: at,
                    turn: transform.rotation,
                });
            }
        }
    }

    /// Turns each projectile's model drawing along its last step, the way from the point its sim
    /// place was drawn at before to the one now, its model's `+x` along it and its top up; a
    /// step of no length keeps its turn. A drawing its chassis tilts keeps the turn for its
    /// chassis to turn further.
    pub(super) fn head(
        shots: MovedShots<'_, '_>,
        lifts: Lifts<'_>,
        mut roots: Query<'_, '_, (&mut ShotHeading, &mut Transform, Has<Tilts>)>,
    ) {
        let heights = lifts.get();
        for (&position, drawing) in &shots {
            let Ok((mut heading, mut transform, tilts)) = roots.get_mut(drawing.root()) else {
                continue;
            };
            let to = map_metric::ground(position, heights);
            if let Some(turn) = ShotHeading::along(to - heading.from) {
                heading.turn = turn;
                if !tilts {
                    transform.rotation = turn;
                }
            }
            heading.from = to;
        }
    }
}

#[cfg(test)]
mod tests;
