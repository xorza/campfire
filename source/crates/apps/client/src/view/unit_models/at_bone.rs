use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;

use crate::view::unit_looks::look_scenes::NodePlace;

/// A model drawn at a node of the first model of its draw's state, its host, which stands where
/// that node does each frame: the host, the node's place among the names of the host's scene, the
/// node as its host's dressing found it, and the model's own scale (02-engine-core.md, A model
/// may be drawn at another's bone).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct AtBone {
    pub(super) host: Entity,
    pub(super) bone: NodePlace,
    pub(super) scale: f32,
    pub(super) node: BoneNode,
}

/// The node a model at a bone stands at, as its host's dressing found it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BoneNode {
    /// The host's scene has not spawned.
    Waiting,
    At(Entity),
    /// The host's scene holds no node of the name, which the model then never follows.
    Missing,
}

impl AtBone {
    /// A model of `scale` drawn at the node at `bone` of the scene of `host`.
    pub(crate) const fn new(host: Entity, bone: NodePlace, scale: f32) -> Self {
        Self {
            host,
            bone,
            scale,
            node: BoneNode::Waiting,
        }
    }

    /// Whether it stands at a node of `host`.
    pub(crate) fn follows(&self, host: Entity) -> bool {
        self.host == host
    }

    /// Whether it found its host's node, where each frame then stands it.
    pub(crate) const fn stands(&self) -> bool {
        matches!(self.node, BoneNode::At(_))
    }
}

#[cfg(test)]
pub(crate) mod reach_in {
    use super::*;

    impl AtBone {
        /// It, having found `node` of its host.
        pub(crate) const fn found(self, node: Entity) -> Self {
            Self {
                node: BoneNode::At(node),
                ..self
            }
        }
    }
}
