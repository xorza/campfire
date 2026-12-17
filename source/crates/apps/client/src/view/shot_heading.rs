use bevy::ecs::component::Component;
use bevy::math::{Quat, Vec3};

/// On the root of a projectile's model drawing, which turns along its flight: the point its sim
/// place was drawn at last, where its next step starts, and its turn along its last step, which a
/// chassis turns further (02-engine-core.md, The client draws a projectile with its look).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct ShotHeading {
    pub(crate) from: Vec3,
    pub(crate) turn: Quat,
}

impl ShotHeading {
    /// The turn that points `+x` along `way` with `+y` up: its yaw about the vertical, then its
    /// pitch above the ground plane; none for a way of no length.
    pub(crate) fn along(way: Vec3) -> Option<Quat> {
        if way == Vec3::ZERO {
            return None;
        }
        let level = way.x.hypot(way.z);
        let yaw = (-way.z).atan2(way.x);
        let pitch = way.y.atan2(level);
        Some(Quat::from_rotation_y(yaw) * Quat::from_rotation_z(pitch))
    }
}
