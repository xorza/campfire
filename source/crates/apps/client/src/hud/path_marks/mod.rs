use std::f32::consts::FRAC_PI_2;

use bevy::camera::visibility::Visibility;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::Allow;
use bevy::ecs::system::{Commands, Local, Query, Res};
use bevy::input::ButtonInput;
use bevy::input::keyboard::KeyCode;
use bevy::math::{Quat, Vec3};
use bevy::mesh::Mesh3d;
use bevy::pbr::MeshMaterial3d;
use bevy::transform::components::Transform;
use campfire_math::Vec3 as SimVec3;
use campfire_orders::Waypoints;
use campfire_sim::{EntityIndex, Position, Unpredicted};
use campfire_units::{Destination, Owner};

use crate::hud::HudPalette;
use crate::input_map::InputMap;
use crate::own_player::OwnPlayer;
use crate::selection::marked_units::MarkedUnits;
use crate::view::float_num::FloatNum;
use crate::view::ground_heights::GroundHeights;
use crate::view::scene_view::MARKS;

/// The path of each selected unit of the player's on a path of waypoints, shown while the
/// waypoints' modifier is held: a line from the unit through its destination and each point, and a
/// ring at each, as Zero Hour's `W3DWaypointBuffer::drawWaypoints` (02-engine-core.md, A path shows
/// while its modifier is held). Its quads and rings are kept and shown again, never despawned, so
/// they grow to the most a frame showed: the marked units times a path's most points, and one; a
/// shape despawned with its match leaves the pool.
#[derive(Debug, Default)]
pub(super) struct PathMarks {
    lines: Vec<Entity>,
    rings: Vec<Entity>,
}

/// The shapes of the paths a frame shows: a quad along each leg, a ring at each point past a
/// unit's own place.
#[derive(Debug, Default, PartialEq)]
pub(super) struct PathShapes {
    pub(super) lines: Vec<Transform>,
    pub(super) rings: Vec<Transform>,
}

/// The units whose paths a frame may show: their places, owners, destinations and paths.
type Walkers<'w, 's> = Query<
    'w,
    's,
    (
        &'static Position,
        &'static Owner,
        &'static Destination,
        &'static Waypoints,
    ),
    Allow<Unpredicted>,
>;

/// A leg's width, a ring's radius, and how far over the ground both lie, over a selected unit's
/// ring.
const LINE_WIDTH: f32 = 0.15;
const RING_RADIUS: f32 = 0.4;
const PATH_LIFT: f32 = 0.045;

impl PathShapes {
    /// Adds the shapes of the path through `points`, drawn points in their order, the unit's own
    /// place first: a quad of the leg's length along each leg that moves on the ground plane,
    /// level across it, and a flat ring at each point but the first.
    pub(super) fn add(&mut self, points: &[Vec3]) {
        let lift = Vec3::Y * PATH_LIFT;
        for leg in points.windows(2) {
            let along = leg[1] - leg[0];
            if along.x == 0.0 && along.z == 0.0 {
                continue;
            }
            let middle = (leg[0] + leg[1]) / 2.0 + lift;
            self.lines.push(
                Transform::from_translation(middle)
                    .looking_to(along, Vec3::Y)
                    .with_scale(Vec3::new(LINE_WIDTH, 1.0, along.length())),
            );
        }
        let rings = points.iter().skip(1).map(|&point| {
            Transform::from_translation(point + lift)
                .with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
                .with_scale(Vec3::splat(RING_RADIUS))
        });
        self.rings.extend(rings);
    }

    fn clear(&mut self) {
        self.lines.clear();
        self.rings.clear();
    }
}

impl PathMarks {
    /// Shows the paths of the marked units of the player's while the waypoints' modifier is held,
    /// each point on the drawn ground, and hides every shape else.
    #[expect(
        clippy::too_many_arguments,
        reason = "a system takes each resource and query it reads"
    )]
    pub(super) fn show(
        (keys, input): (Res<'_, ButtonInput<KeyCode>>, Res<'_, InputMap>),
        (marked, index, heights): (
            Res<'_, MarkedUnits>,
            Res<'_, EntityIndex>,
            Option<Res<'_, GroundHeights>>,
        ),
        own: OwnPlayer<'_, '_>,
        walkers: Walkers<'_, '_>,
        palette: Res<'_, HudPalette>,
        (mut marks, mut shapes, mut points): (
            Local<'_, Self>,
            Local<'_, PathShapes>,
            Local<'_, Vec<Vec3>>,
        ),
        mut shown: Query<'_, '_, (&mut Transform, &mut Visibility)>,
        mut commands: Commands<'_, '_>,
    ) {
        shapes.clear();
        let player = own.player_slot();
        let drawn = |at: SimVec3| {
            let (x, z) = (at.x.float(), at.z.float());
            let y = heights
                .as_ref()
                .map_or_else(|| at.y.float(), |heights| heights.at(x, z));
            Vec3::new(x, y, z)
        };
        let walking = marked.units().iter().filter_map(|&unit| {
            let (position, owner, destination, waypoints) = walkers.get(index.get(unit)?).ok()?;
            let path = waypoints.path().filter(|path| !path.is_empty())?;
            (Some(owner.player_slot()) == player).then_some((position, destination, path))
        });
        if input.waypoints(&keys) {
            for (position, destination, path) in walking {
                points.clear();
                points.push(drawn(position.get()));
                points.extend(destination.get().map(drawn));
                points.extend(path.iter().map(|&point| drawn(point)));
                shapes.add(&points);
            }
        }
        let PathShapes { lines, rings } = &*shapes;
        let Self {
            lines: line_marks,
            rings: ring_marks,
        } = &mut *marks;
        for (kept, wanted, mesh) in [
            (line_marks, lines, &palette.quad),
            (ring_marks, rings, &palette.ring),
        ] {
            // A shape a match's end took is gone from the pool.
            kept.retain(|&mark| shown.contains(mark));
            for (at, &mark) in kept.iter().enumerate() {
                let Ok((mut transform, mut visibility)) = shown.get_mut(mark) else {
                    continue;
                };
                match wanted.get(at) {
                    Some(&wanted) => {
                        transform.set_if_neq(wanted);
                        visibility.set_if_neq(Visibility::Inherited);
                    }
                    None => {
                        visibility.set_if_neq(Visibility::Hidden);
                    }
                }
            }
            let spawned = wanted.iter().skip(kept.len()).map(|&transform| {
                commands
                    .spawn((
                        Mesh3d(mesh.clone()),
                        MARKS,
                        MeshMaterial3d(palette.selected.clone()),
                        transform,
                    ))
                    .id()
            });
            kept.extend(spawned);
        }
    }
}

#[cfg(test)]
mod tests;
