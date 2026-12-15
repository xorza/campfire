use campfire_common::DeclaredName;
use serde::{Deserialize, Serialize};

/// A particle system a draw's state or transition runs while its unit's drawing shows it: the
/// system, by its name in the effects file, and the node it stands at, none for one at its unit
/// (02-engine-core.md, A state runs systems at its bones).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StateSystem {
    pub system: DeclaredName,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bone: Option<StateBone>,
}

/// The node a state's system stands at: of the model at the place `model` among what the draw
/// shows, the node of the name `node`; a model or a node it does not hold stands the system at its
/// unit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StateBone {
    pub model: u8,
    pub node: String,
}

/// Where a draw's systems stand as its models move: where their nodes stood in their unit's frame
/// as they started, turned by their nodes' heading alone, moving with their unit, as Zero Hour
/// places a state's systems; or at their nodes each frame, as a draw of
/// `ParticlesAttachedToAnimatedBones` keeps them (02-engine-core.md, A state runs systems at its
/// bones).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemBones {
    #[default]
    Placed,
    Followed,
}

impl SystemBones {
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's `skip_serializing_if` passes a reference"
    )]
    pub(crate) const fn is_placed(&self) -> bool {
        matches!(self, Self::Placed)
    }
}
