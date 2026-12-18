use std::time::Duration;

use bevy::camera::visibility::Visibility;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::entity::Entity;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, Res, ResMut};
use bevy::time::Time;

use crate::view::view_clock::ViewClock;

/// The muzzle flashes shots show, each node until the time it hides again, as Zero Hour shows a
/// barrel's flash while its recoil starts and hides it each frame after (`W3DModelDraw::
/// handleClientRecoil`) (02-engine-core.md, A shot shows its barrel's flash).
#[derive(Resource, Debug, Default)]
pub(crate) struct MuzzleFlashes {
    shown: Vec<ShownFlash>,
}

/// A node a shot shows, and the time it hides again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ShownFlash {
    node: Entity,
    until: Duration,
}

impl MuzzleFlashes {
    /// Shows each of `nodes`, a flash's, which its model's dressing found and its state hides,
    /// until `until`; a node shown already, until then, as a shot starts its barrel's recoil
    /// again.
    pub(crate) fn show(
        &mut self,
        nodes: &[Entity],
        until: Duration,
        visibilities: &mut Query<'_, '_, &mut Visibility>,
    ) {
        for &node in nodes {
            let Ok(mut visibility) = visibilities.get_mut(node) else {
                continue;
            };
            visibility.set_if_neq(Visibility::Inherited);
            match self.shown.iter_mut().find(|shown| shown.node == node) {
                Some(shown) => shown.until = until,
                None => self.shown.push(ShownFlash { node, until }),
            }
        }
    }

    /// Hides each flash whose time ended, of a node still drawn.
    pub(crate) fn hide_ended(
        time: Res<'_, Time<ViewClock>>,
        mut flashes: ResMut<'_, Self>,
        mut visibilities: Query<'_, '_, &mut Visibility>,
    ) {
        if flashes.shown.is_empty() {
            return;
        }
        let now = time.elapsed();
        flashes.shown.retain(|shown| {
            if now < shown.until {
                return true;
            }
            if let Ok(mut visibility) = visibilities.get_mut(shown.node) {
                visibility.set_if_neq(Visibility::Hidden);
            }
            false
        });
    }
}

#[cfg(test)]
mod tests;
