use serde::{Deserialize, Serialize};

use crate::hud_file::tag_mark::MarkTint;

/// What flashes over a unit as the player selects it (02-engine-core.md, A selection flashes its units):
/// the color `tint` adds to its models' light, whole in the frame it is selected and faded out
/// over `fade_ms`, as Zero Hour's `Drawable::flashAsSelected` plays its tint envelope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SelectionFlash {
    pub tint: MarkTint,
    pub fade_ms: u32,
}
