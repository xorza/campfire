use std::collections::BTreeMap;

use campfire_client_files::StateSystem;
use campfire_common::DeclaredName;
use tracing::error;

use crate::view::system_id::SystemId;
use crate::view::unit_looks::look_model::LookModel;
use crate::view::unit_looks::look_scenes::{LookScenes, NodePlace};

/// A particle system a state or a transition runs while its drawing shows it, its name resolved
/// as the looks load: its id in the effects' book, and the node it stands at, none for one at its
/// unit (02-engine-core.md, A state runs systems at its bones).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SystemAt {
    pub(crate) system: SystemId,
    pub(crate) bone: Option<ModelNode>,
}

/// A node of a model a state shows: the model's place among what it shows, and the node's place
/// among the names of the model's scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ModelNode {
    pub(crate) model: u8,
    pub(crate) node: NodePlace,
}

impl SystemAt {
    /// The systems of `systems`, a state's or a transition's, each of the id `ids` gives its name
    /// and its node placed in the scene of its model among `models`, what it shows; a system the
    /// effects lack is logged and runs not, and one of a model it does not show stands at its
    /// unit.
    pub(super) fn all(
        systems: &[StateSystem],
        models: &[LookModel],
        ids: &BTreeMap<DeclaredName, SystemId>,
        scenes: &mut LookScenes,
    ) -> Box<[Self]> {
        let of = |state: &StateSystem| {
            let Some(&system) = ids.get(&state.system) else {
                error!(system = %state.system, "a state's system is none of the effects'");
                return None;
            };
            let bone = state.bone.as_ref().and_then(|bone| {
                let scene = models.get(usize::from(bone.model))?.scene;
                Some(ModelNode {
                    model: bone.model,
                    node: scenes.node(scene, &bone.node)?,
                })
            });
            Some(Self { system, bone })
        };
        systems.iter().filter_map(of).collect()
    }
}
