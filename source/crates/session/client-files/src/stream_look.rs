use std::num::NonZeroU8;

use campfire_math::Num;
use campfire_values::PackagePath;
use serde::{Deserialize, Serialize};

/// A projectile type's stream: the strip the client draws through the living projectiles of one
/// source and one action fired at one aim, in the order fired (streams-fire-and-poison.md, A
/// stream is a look of its shots). Its texture, its width in metres, the times the texture repeats
/// between two shots, the share of the texture it scrolls along the strip a second, and the most
/// of the newest shots it passes through, all of them with none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StreamLook {
    pub texture: PackagePath,
    pub width: Num,
    pub tiles: Num,
    pub scroll: Num,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shots: Option<NonZeroU8>,
}
