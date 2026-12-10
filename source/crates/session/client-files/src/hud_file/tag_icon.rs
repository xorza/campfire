use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use crate::panel_icon::PanelIcon;

/// What a tag's mark shows over its unit's bars: `frames`, at least one, each shown for
/// `frame_ms` rounded up to whole ticks of the match, in a loop, as Zero Hour's `Anim2D` loops
/// an `Animation2D.ini` animation of an `AnimationDelay` (02-engine-core.md, A tag's mark may
/// show an icon).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TagIcon {
    frames: Vec<PanelIcon>,
    frame_ms: u32,
}

/// `TagIcon` as a file writes it, before its check.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TagIconFields {
    frames: Vec<PanelIcon>,
    frame_ms: u32,
}

impl TagIcon {
    /// The icon of `frames`, each shown for `frame_ms`; none of no frame.
    pub fn new(frames: Vec<PanelIcon>, frame_ms: u32) -> Option<Self> {
        (!frames.is_empty()).then_some(Self { frames, frame_ms })
    }

    /// Its frames, in their order, at least one.
    pub fn frames(&self) -> &[PanelIcon] {
        &self.frames
    }

    pub const fn frame_ms(&self) -> u32 {
        self.frame_ms
    }
}

/// A package's file is untrusted, so an icon of no frame fails to read.
impl<'de> Deserialize<'de> for TagIcon {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let TagIconFields { frames, frame_ms } = TagIconFields::deserialize(deserializer)?;
        Self::new(frames, frame_ms).ok_or_else(|| D::Error::custom("a tag's icon has a frame"))
    }
}
