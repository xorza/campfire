use std::num::NonZeroU32;

use campfire_common::DeclaredName;
use serde::{Deserialize, Serialize};

/// The sound of an action's shot, by its name in the effects file (02-engine-core.md, A sound is
/// an effect), and how long past each shot its play lasts, none for a play no shot holds: a loop a
/// shot starts when none plays, and each shot holds (02-engine-core.md, A loop is held).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FireSound {
    pub sound: DeclaredName,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held_ms: Option<NonZeroU32>,
}
