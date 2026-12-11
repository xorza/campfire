use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Query;
use bevy::math::Quat;
use bevy::transform::components::Transform;
use campfire_combat::TurretAim;
use campfire_math::Num;

use crate::view::float_num::FloatNum;

/// On a model whose scene holds a node its unit's turret turns, not on its drawing's root: the
/// node its turret's angle turns and the one its pitch turns, each if the model has one. It goes
/// with its model, so no drawing names a node that is gone, and a look whose angle and pitch nodes
/// are of two models turns both.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct TurretNodes {
    pub(super) angle: Option<TurretNode>,
    pub(super) pitch: Option<TurretNode>,
}

/// A node of a model a turret turns, its rotation before the turn, its rest, as its model holds
/// it, or the rotation its clip last gave it, and the rotation the turn last wrote.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct TurretNode {
    pub(super) node: Entity,
    pub(super) base: Quat,
    pub(super) written: Quat,
}

impl TurretNode {
    /// The node `node` at rest at `rest`, which no turn wrote yet.
    pub(super) const fn at_rest(node: Entity, rest: Quat) -> Self {
        Self {
            node,
            base: rest,
            written: rest,
        }
    }
}

impl TurretNodes {
    /// Turns its nodes of `nodes` to `aim`: each node's base turned about its own up by the angle,
    /// and about its own side by the pitch, raising its forward, as Zero Hour's `W3DModelDraw`
    /// controls a turret's bones in their own frames (02-engine-core.md, The client draws a
    /// projectile with its look). A node whose rotation is no longer the one its last turn wrote
    /// was posed by its clip, and takes the clip's rotation as its base, as W3D applies a
    /// captured bone after its animation (`PivotClass::Capture_Update`); a clip that moves the
    /// node and leaves its rotation leaves the base, so the turn is not turned again. A node is
    /// written only when its rotation changes.
    pub(super) fn turn(&mut self, aim: TurretAim, nodes: &mut Query<'_, '_, &mut Transform>) {
        let radians = |degrees: Num| degrees.float().to_radians();
        let turns = [
            (&mut self.angle, Quat::from_rotation_y(radians(aim.angle()))),
            (&mut self.pitch, Quat::from_rotation_z(radians(aim.pitch()))),
        ];
        for (turret, turn) in turns {
            let Some(turret) = turret else {
                continue;
            };
            let Ok(mut transform) = nodes.get_mut(turret.node) else {
                continue;
            };
            if transform.rotation != turret.written {
                turret.base = transform.rotation;
            }
            let rotation = turret.base * turn;
            turret.written = rotation;
            if transform.rotation != rotation {
                transform.rotation = rotation;
            }
        }
    }
}
