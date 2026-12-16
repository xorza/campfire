use campfire_values::PackagePath;
use serde::{Deserialize, Serialize};

use crate::pixel_rect::PixelRect;

/// An image the client draws on the screen, as a button's on the command panel or a window's: the
/// rectangle `rect` of the package's texture `texture`, which the client draws through Bevy UI's
/// image node, so a game's atlas of images converts once (02-engine-core.md, An icon is a
/// rectangle of a texture).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PanelIcon {
    pub texture: PackagePath,
    pub rect: PixelRect,
}
