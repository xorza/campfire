use std::time::Duration;

use campfire_client_files::FireBone;

use crate::view::unit_looks::look_model::LookModel;
use crate::view::unit_looks::look_scenes::{LookScenes, NodePlace};

/// The barrels a weapon slot fires from in a state, and the place among the state's models of
/// the model whose nodes they name (02-engine-core.md, A carried model's barrels are its
/// carrier's).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StateBarrels {
    pub(crate) slot: u8,
    pub(crate) model: u8,
    pub(crate) barrels: Box<[BarrelAt]>,
}

/// A barrel of a weapon slot, by places in its model's scene: the node its shot's fire effect
/// plays at, none for a barrel whose shot plays it at its unit; and its muzzle flash, none for a
/// barrel of none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BarrelAt {
    pub(crate) bone: Option<NodePlace>,
    pub(crate) flash: Option<FlashAt>,
}

/// A barrel's muzzle flash: the nodes at `node`, which its state hides, and which each shot of
/// the barrel shows for `time`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FlashAt {
    pub(crate) node: NodePlace,
    pub(crate) time: Duration,
}

impl StateBarrels {
    /// The barrels of `bones`, a state's, each name placed in the scene of its model among
    /// `models`, the state's; a slot whose model the state holds none of names no node, and its
    /// shots play at their unit.
    pub(super) fn all(
        bones: &[FireBone],
        models: &[LookModel],
        scenes: &mut LookScenes,
    ) -> Box<[Self]> {
        let of = |bone: &FireBone| {
            let scene = models.get(usize::from(bone.model)).map(|model| model.scene);
            let mut place = |name: &str| scenes.node(scene?, name);
            let barrels = bone.barrels.iter().map(|barrel| BarrelAt {
                bone: barrel.bone.as_deref().and_then(&mut place),
                flash: barrel.flash.as_ref().and_then(|flash| {
                    Some(FlashAt {
                        node: place(&flash.node)?,
                        time: Duration::from_millis(u64::from(flash.ms)),
                    })
                }),
            });
            Self {
                slot: bone.slot,
                model: bone.model,
                barrels: barrels.collect(),
            }
        };
        bones.iter().map(of).collect()
    }
}
