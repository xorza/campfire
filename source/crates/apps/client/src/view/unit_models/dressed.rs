use std::time::Duration;

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;

use crate::view::look_clips::ClipHidden;
use crate::view::node_mask::NodeMask;
use crate::view::unit_looks::look_scenes::NodePlace;
use crate::view::unit_looks::state_barrels::BarrelAt;
use crate::view::unit_models::ModelPivots;

/// On a dressed model: the nodes its look hides, its pivots, none for a model of no hierarchy,
/// its spawned nodes of each name of its scene, found once, in the one walk of its dressing, and
/// the names it hides, as a mask.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
#[require(ClipHidden)]
pub(crate) struct Dressed {
    pub(crate) hidden: Vec<Entity>,
    pub(crate) pivots: Option<ModelPivots>,
    pub(super) nodes: NamedNodes,
    pub(super) hides: NodeMask,
}

/// A spawned model's nodes of each name of its scene, by the name's place: one run of nodes,
/// those of the name at `at` in `nodes[starts[at]..starts[at + 1]]`, so a shot that hides a
/// clip's round, a barrel or a flash names no node. It holds one more start than the names its
/// scene held as it was dressed, and a place past them reads as no node.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct NamedNodes {
    nodes: Vec<Entity>,
    starts: Vec<u32>,
}

/// A barrel's nodes of a dressed model: the node its shot's fire effect plays at, none for a
/// barrel of no bone or a model of no such node, and its flash, none for a barrel of none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BarrelNodes<'a> {
    pub(crate) bone: Option<Entity>,
    pub(crate) flash: Option<FlashNodes<'a>>,
}

/// A flash's nodes of a dressed model, each of its name, and the time a shot shows them for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FlashNodes<'a> {
    pub(crate) nodes: &'a [Entity],
    pub(crate) time: Duration,
}

impl Dressed {
    /// Its spawned nodes of the name at `at` of its scene.
    pub(crate) fn nodes_at(&self, at: NodePlace) -> &[Entity] {
        self.nodes.at(at.index())
    }

    /// The nodes of `barrel`, a barrel of its scene: the first of its bone's name, and every
    /// node of its flash's.
    pub(crate) fn barrel(&self, barrel: BarrelAt) -> BarrelNodes<'_> {
        BarrelNodes {
            bone: barrel
                .bone
                .and_then(|bone| self.nodes_at(bone).first().copied()),
            flash: barrel.flash.map(|flash| FlashNodes {
                nodes: self.nodes_at(flash.node),
                time: flash.time,
            }),
        }
    }
}

impl NamedNodes {
    /// The nodes `placed` gives, each with its name's place, of a scene of `names` names, each
    /// name's in the order met.
    pub(super) fn of(names: usize, placed: &mut [(NodePlace, Entity)]) -> Self {
        placed.sort_by_key(|&(at, _)| at);
        let mut starts = Vec::new();
        starts.reserve_exact(names + 1);
        let mut next = 0;
        for at in 0..=names {
            while next < placed.len() && placed[next].0.index() < at {
                next += 1;
            }
            starts.push(u32::try_from(next).expect("a model's nodes fit u32"));
        }
        Self {
            nodes: placed.iter().map(|&(_, node)| node).collect(),
            starts,
        }
    }

    /// The nodes of the name at the place `at`.
    pub(super) fn at(&self, at: usize) -> &[Entity] {
        let start = |at: usize| self.starts.get(at).map(|&start| start as usize);
        match (start(at), start(at + 1)) {
            (Some(from), Some(to)) => &self.nodes[from..to],
            _ => &[],
        }
    }

    /// The nodes of each name `mask` holds.
    pub(super) fn of_mask(&self, mask: NodeMask) -> impl Iterator<Item = Entity> + '_ {
        mask.iter().flat_map(|at| self.at(at).iter().copied())
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use super::*;

    impl Dressed {
        /// A dressed model that hid `hidden`, of `pivots`, its look naming no node.
        pub(crate) fn hiding(hidden: Vec<Entity>, pivots: Option<ModelPivots>) -> Self {
            Self {
                hidden,
                pivots,
                nodes: NamedNodes::default(),
                hides: NodeMask::default(),
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod reach_in {
    use super::*;

    impl Dressed {
        /// A dressed model of a scene of `names` names that found `placed`, each node with its
        /// name's place, hiding none, of no pivot.
        pub(crate) fn naming(names: usize, placed: &mut [(NodePlace, Entity)]) -> Self {
            Self {
                hidden: Vec::new(),
                pivots: None,
                nodes: NamedNodes::of(names, placed),
                hides: NodeMask::default(),
            }
        }
    }
}
