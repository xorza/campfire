use std::f32::consts::FRAC_PI_2;
use std::time::Duration;

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::{Allow, Changed, Without};
use bevy::ecs::system::{Commands, Query, Res};
use bevy::math::{Quat, Vec3};
use bevy::mesh::Mesh3d;
use bevy::pbr::MeshMaterial3d;
use bevy::time::Time;
use bevy::transform::components::Transform;
use campfire_sim::Unpredicted;
use campfire_units::Life;

use crate::hud::HudPalette;
use crate::hud::gauge::{Gauge, GaugeKind};
use crate::hud::gauged::{Bars, GaugeStand, Roots};
use crate::view::drawing::Drawing;
use crate::view::look::UnitShape;
use crate::view::scene_view::MARKS;

/// A ring on the ground where a hit landed, as wide as its unit's reach at first: it widens for
/// `RING_TIME`, then goes.
#[derive(Component, Debug)]
pub(crate) struct Ring {
    /// When it appeared, in app time.
    pub(crate) since: Duration,
    /// Its unit's reach, its first scale.
    pub(crate) reach: f32,
}

/// The drawn units whose life changed.
type Hurt<'w, 's> =
    Query<'w, 's, (&'static Life, &'static Drawing), (Changed<Life>, Allow<Unpredicted>)>;

/// How long a ring shows.
const RING_TIME: Duration = Duration::from_millis(350);

impl Ring {
    /// How wide the ring is at `now` of app time, its scale: its reach times its growth; `None`
    /// once it is done. Only the difference of two times becomes an `f32`, so a long session loses
    /// no precision.
    pub(crate) fn scale(&self, now: Duration) -> Option<f32> {
        let done = now.saturating_sub(self.since).as_secs_f32() / RING_TIME.as_secs_f32();
        (done < 1.0).then_some(self.reach * (1.0 + 0.8 * done))
    }

    /// Puts a ring on the ground where a unit's life dropped since its gauge last showed it, as
    /// wide as the unit's reach.
    pub(super) fn mark_hits(
        time: Res<'_, Time>,
        palette: Res<'_, HudPalette>,
        (units, gauged): (Hurt<'_, '_>, Roots<'_, '_>),
        roots: Query<'_, '_, (&Transform, &UnitShape), Without<GaugeStand>>,
        bars: Bars<'_, '_>,
        mut gauges: Query<'_, '_, &mut Gauge>,
        mut commands: Commands<'_, '_>,
    ) {
        for (life, drawing) in &units {
            let parts = gauged
                .get(drawing.root())
                .ok()
                .and_then(|gauged| gauged.stand);
            let (Some(parts), Ok((root, shape))) = (parts, roots.get(drawing.root())) else {
                continue;
            };
            let Ok(children) = bars.get(parts.bars) else {
                continue;
            };
            let mut gauges = gauges.iter_many_mut(children);
            while let Some(gauge) = gauges.fetch_next() {
                let Ok(mut gauge) = gauge else {
                    continue;
                };
                let GaugeKind::Life { shown } = &mut gauge.kind else {
                    continue;
                };
                let current = life.current();
                if shown.is_some_and(|shown| current < shown) {
                    commands.spawn((
                        Mesh3d(palette.ring.clone()),
                        MARKS,
                        MeshMaterial3d(palette.hit.clone()),
                        Transform::from_translation(root.translation + Vec3::Y * 0.05)
                            .with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
                            .with_scale(Vec3::splat(shape.reach())),
                        Self {
                            since: time.elapsed(),
                            reach: shape.reach(),
                        },
                    ));
                }
                *shown = Some(current);
            }
        }
    }

    pub(super) fn widen(
        time: Res<'_, Time>,
        mut rings: Query<'_, '_, (Entity, &Self, &mut Transform)>,
        mut commands: Commands<'_, '_>,
    ) {
        for (entity, ring, mut transform) in &mut rings {
            match ring.scale(time.elapsed()) {
                Some(scale) => transform.scale = Vec3::splat(scale),
                None => commands.entity(entity).despawn(),
            }
        }
    }
}

#[cfg(test)]
mod tests;
