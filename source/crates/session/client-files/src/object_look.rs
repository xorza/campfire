use campfire_common::DeclaredName;
use campfire_values::PackagePath;
use serde::{Deserialize, Serialize};

use crate::client_model::ClientModel;
use crate::sway_look::SwayLook;

/// The look of a map's client object: the models drawn at its place, all of them, its variants,
/// the models it draws in their stead on a map of their conditions, and how it sways in the
/// breeze, of a look that sways; no client object is
/// built, turns a turret or varies, so a file that gives one those fails to read
/// (02-engine-core.md, A client object's look is models and variants).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObjectLook {
    pub models: Vec<ClientModel>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variants: Vec<LookVariant>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sway: Option<SwayLook>,
}

/// An object look's models on a map of some conditions, as a night or snowy weather, by name:
/// any game names its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LookVariant {
    pub conditions: Vec<DeclaredName>,
    pub models: Vec<ClientModel>,
}

impl ObjectLook {
    /// Adds to `files` the file of each model it draws, and of each its variants draw.
    pub(crate) fn model_files<'a>(&'a self, files: &mut Vec<&'a PackagePath>) {
        let Self {
            models,
            variants,
            sway: _,
        } = self;
        let varied = variants.iter().flat_map(|variant| {
            let LookVariant {
                conditions: _,
                models,
            } = variant;
            models
        });
        files.extend(models.iter().chain(varied).map(ClientModel::file));
    }

    /// The look of `models`, of no variant.
    pub const fn new(models: Vec<ClientModel>) -> Self {
        Self {
            models,
            variants: Vec::new(),
            sway: None,
        }
    }

    /// The models it draws in `conditions`: those of its variant whose conditions have the most
    /// in common with them, of a tie the one of the fewest they lack, of a tie the first, its own
    /// models counted first as of no condition.
    pub fn models_in(&self, conditions: &[DeclaredName]) -> &[ClientModel] {
        let mut best = None;
        let (mut most, mut fewest) = (0, 0);
        for (at, variant) in self.variants.iter().enumerate() {
            let common = variant
                .conditions
                .iter()
                .filter(|condition| conditions.contains(condition))
                .count();
            let lacked = variant.conditions.len() - common;
            if common > most || (common >= most && lacked < fewest) {
                (best, most, fewest) = (Some(at), common, lacked);
            }
        }
        best.map_or(&self.models, |at| &self.variants[at].models)
    }
}
