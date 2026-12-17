use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Query;
use bevy::math::{Quat, Vec3};
use bevy::transform::components::Transform;
use campfire_client_files::{Axle, WheelSide};

use crate::view::wheel_pose::WheelPose;

/// On a model whose scene holds a tire of its look, not on its drawing's root: its tires, the
/// radians each spins a metre its drawing rolls, and those its rear spins more a step it slides
/// (02-engine-core.md, A look's tires turn as its unit drives). It goes with its model, as a
/// turret's nodes do.
#[derive(Component, Debug, Clone, PartialEq)]
pub(crate) struct TireNodes {
    pub(super) tires: Box<[TireNode]>,
    pub(super) spin: f32,
    pub(super) slide: f32,
}

/// A tire's node of a model, its axle and its side, its place and its rotation before its turn,
/// its rest, as its model holds them, or those its clip last gave it, and those the turn last
/// wrote.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct TireNode {
    pub(super) node: Entity,
    pub(super) axle: Axle,
    pub(super) side: WheelSide,
    pub(super) base: Transform,
    pub(super) written: Transform,
}

impl TireNodes {
    /// Turns its tires of `nodes` by `pose`: each moved up its wheel's offset and turned about
    /// its own up by its steer, a front tire's, then about its axle by its spin, in its own frame
    /// past its base, as `W3DTruckDraw` controls a tire's bone by `Adjust_Z_Translation`,
    /// `Rotate_Z` and `Rotate_Y` after its animation (02-engine-core.md, A tire turns after its
    /// clip). A place or a rotation no longer the one its last turn wrote was posed by its clip,
    /// which its base takes, each apart, as a turret's node takes it. A node is written only when
    /// it changes.
    pub(super) fn turn(&mut self, pose: &WheelPose, nodes: &mut Query<'_, '_, &mut Transform>) {
        for tire in &mut self.tires {
            let Ok(mut transform) = nodes.get_mut(tire.node) else {
                continue;
            };
            if transform.translation != tire.written.translation {
                tire.base.translation = transform.translation;
            }
            if transform.rotation != tire.written.rotation {
                tire.base.rotation = transform.rotation;
            }
            let steer = match tire.axle {
                Axle::Front => Quat::from_rotation_y(pose.steer),
                Axle::Rear => Quat::IDENTITY,
            };
            // A W3D turn about its left, `y`, is one about the glTF node's `−z`.
            let spin = Quat::from_rotation_z(-pose.spin(tire.axle, self.spin, self.slide));
            let height = pose.heights[WheelPose::wheel(tire.axle, tire.side)];
            let base = tire.base;
            tire.written = Transform {
                translation: base.translation + base.rotation * Vec3::new(0.0, height, 0.0),
                rotation: base.rotation * steer * spin,
                scale: transform.scale,
            };
            if transform.translation != tire.written.translation
                || transform.rotation != tire.written.rotation
            {
                transform.translation = tire.written.translation;
                transform.rotation = tire.written.rotation;
            }
        }
    }
}
