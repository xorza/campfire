use std::num::NonZeroU32;

use crate::error::RgbaImageError;

/// An image of 8-bit RGBA pixels, row by row from the top: its width and its height in pixels,
/// each one at least, and its pixels, four bytes each.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaImage {
    width: NonZeroU32,
    height: NonZeroU32,
    pixels: Vec<u8>,
}

impl RgbaImage {
    /// The bytes a pixel takes: 8-bit RGBA.
    pub(crate) const PIXEL: usize = 4;

    /// The image of `width` by `height` pixels of `pixels`; an error for a size of no pixel, or
    /// pixels of another length than four bytes of each.
    pub fn new(width: u32, height: u32, pixels: Vec<u8>) -> Result<Self, RgbaImageError> {
        let (Some(width), Some(height)) = (NonZeroU32::new(width), NonZeroU32::new(height)) else {
            return Err(RgbaImageError::Empty);
        };
        let pixel = u64::try_from(Self::PIXEL).expect("4 fits a u64");
        let expected = u64::from(width.get()) * u64::from(height.get()) * pixel;
        if u64::try_from(pixels.len()) != Ok(expected) {
            return Err(RgbaImageError::Pixels {
                expected,
                found: pixels.len(),
            });
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    pub const fn width(&self) -> u32 {
        self.width.get()
    }

    pub const fn height(&self) -> u32 {
        self.height.get()
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// The bytes of one of its rows.
    pub(crate) fn row_len(&self) -> usize {
        usize::try_from(self.width()).expect("a u32 fits a usize") * Self::PIXEL
    }
}
