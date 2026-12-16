use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

/// A rectangle in pixels, of a texture or of a window's layout, from its left and top edges to its
/// right and bottom ones, written as `[left, top, right, bottom]`, of at least a pixel each way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(into = "[u16; 4]")]
pub struct PixelRect {
    left: u16,
    top: u16,
    right: u16,
    bottom: u16,
}

impl PixelRect {
    /// The rectangle from `left` and `top` to `right` and `bottom`; none of no pixel each way.
    pub const fn new(left: u16, top: u16, right: u16, bottom: u16) -> Option<Self> {
        if right > left && bottom > top {
            Some(Self {
                left,
                top,
                right,
                bottom,
            })
        } else {
            None
        }
    }

    /// Its edges, left, top, right and bottom.
    pub const fn edges(self) -> [u16; 4] {
        [self.left, self.top, self.right, self.bottom]
    }
}

impl From<PixelRect> for [u16; 4] {
    fn from(rect: PixelRect) -> Self {
        rect.edges()
    }
}

/// A package's file is untrusted, so a rectangle of no pixel fails to read.
impl<'de> Deserialize<'de> for PixelRect {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let [left, top, right, bottom] = <[u16; 4]>::deserialize(deserializer)?;
        Self::new(left, top, right, bottom)
            .ok_or_else(|| D::Error::custom("a rectangle runs right of its left and below its top"))
    }
}
