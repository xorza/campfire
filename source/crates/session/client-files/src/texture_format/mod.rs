use bevy_math::UVec2;

use crate::texture_format::color_texels::ColorTexels;
use crate::texture_format::texel_block::TexelBlock;

/// A texture's format in a package, every one sRGB-encoded color: the block formats a DDS's DXT
/// blocks are, or 8-bit RGBA.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextureFormat {
    /// DXT1: 4 × 4 texels in 8 bytes, with punch-through alpha.
    Bc1,
    /// DXT3: 4 × 4 texels in 16 bytes, explicit 4-bit alpha before the color.
    Bc2,
    /// DXT5: 4 × 4 texels in 16 bytes, interpolated alpha before the color.
    Bc3,
    Rgba8,
}

/// A sample of a format's data format descriptor: its first bit, its count of bits, its channel
/// with its qualifiers, and the top of its range.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Sample {
    pub(crate) offset: u16,
    pub(crate) bits: u8,
    pub(crate) channel: u8,
    pub(crate) upper: u32,
}

/// The qualifier of a sample that is linear in an sRGB format: alpha.
const LINEAR: u8 = 0x10;

/// The four colors a BC block's color half gives, each of sRGB red, green, blue and alpha.
type BlockColors = [[u8; 4]; 4];

/// The bits of a color endpoint's red, green and blue.
const CHANNEL_BITS: [u32; 3] = [5, 6, 5];

impl TextureFormat {
    const ALL: [Self; 4] = [Self::Bc1, Self::Bc2, Self::Bc3, Self::Rgba8];

    /// The format of Vulkan's number `format`; none for one no package texture is.
    pub(crate) fn of_vk_format(format: u32) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|known| known.vk_format() == format)
    }

    /// Vulkan's number for it, `VK_FORMAT_BC1_RGBA_SRGB_BLOCK` and the rest.
    pub(crate) const fn vk_format(self) -> u32 {
        match self {
            Self::Bc1 => 134,
            Self::Bc2 => 136,
            Self::Bc3 => 138,
            Self::Rgba8 => 43,
        }
    }

    /// The side of a block, in texels.
    pub(crate) const fn block_side(self) -> u32 {
        match self {
            Self::Bc1 | Self::Bc2 | Self::Bc3 => 4,
            Self::Rgba8 => 1,
        }
    }

    /// The bytes of a block.
    pub(crate) const fn block_bytes(self) -> u32 {
        match self {
            Self::Bc1 => 8,
            Self::Bc2 | Self::Bc3 => 16,
            Self::Rgba8 => 4,
        }
    }

    /// The bytes of a level of `width` by `height` texels: its blocks, a part block counted
    /// whole; `None` past what `usize` holds.
    pub const fn level_bytes(self, width: u32, height: u32) -> Option<usize> {
        let side = self.block_side();
        let columns = width.div_ceil(side) as usize;
        let rows = height.div_ceil(side) as usize;
        match columns.checked_mul(rows) {
            Some(blocks) => blocks.checked_mul(self.block_bytes() as usize),
            None => None,
        }
    }

    /// The Khronos data format model: `RGBSDA`, or the block model of its compression.
    pub(crate) const fn model(self) -> u8 {
        match self {
            Self::Bc1 => 128,
            Self::Bc2 => 129,
            Self::Bc3 => 130,
            Self::Rgba8 => 1,
        }
    }

    /// Its samples, as Khronos' descriptor of the Vulkan format lists them: a BC1 block's one,
    /// with alpha present; a BC2 or BC3 block's alpha then color; 8-bit red, green, blue and
    /// alpha. Alpha is linear.
    pub(crate) const fn samples(self) -> &'static [Sample] {
        const BLOCK: u32 = u32::MAX;
        match self {
            Self::Bc1 => &[Sample {
                offset: 0,
                bits: 64,
                channel: 1,
                upper: BLOCK,
            }],
            Self::Bc2 | Self::Bc3 => &[
                Sample {
                    offset: 0,
                    bits: 64,
                    channel: 15 | LINEAR,
                    upper: BLOCK,
                },
                Sample {
                    offset: 64,
                    bits: 64,
                    channel: 0,
                    upper: BLOCK,
                },
            ],
            Self::Rgba8 => &[
                Sample {
                    offset: 0,
                    bits: 8,
                    channel: 0,
                    upper: 255,
                },
                Sample {
                    offset: 8,
                    bits: 8,
                    channel: 1,
                    upper: 255,
                },
                Sample {
                    offset: 16,
                    bits: 8,
                    channel: 2,
                    upper: 255,
                },
                Sample {
                    offset: 24,
                    bits: 8,
                    channel: 15 | LINEAR,
                    upper: 255,
                },
            ],
        }
    }
}

impl TextureFormat {
    /// Appends to `texels` a level of `size` texels of this format whose data is `bytes`, its
    /// `level_bytes`, as sRGB red, green, blue and alpha, rows from the top. A block decodes as
    /// Vulkan's specification gives it (Khronos Data Format 1.3, S3TC): its 5:6:5 endpoints
    /// widened by repeating their high bits, the colors between them each rounded to nearest; a
    /// BC1 block of its first endpoint at most its second gives their mean and a transparent
    /// black, a BC2's and a BC3's color half always the four colors; a BC2's alpha is 4 bits
    /// widened, a BC3's two endpoints and the six or four values between them, rounded to
    /// nearest, then 0 and 255. A block past the level's edge is cut to it.
    pub fn decode(self, size: UVec2, bytes: &[u8], texels: &mut Vec<u8>) {
        assert_eq!(
            Some(bytes.len()),
            self.level_bytes(size.x, size.y),
            "a level's bytes"
        );
        if self == Self::Rgba8 {
            texels.extend_from_slice(bytes);
            return;
        }
        let [width, height] = size.to_array().map(|side| side as usize);
        let start = texels.len();
        texels.resize(start + width * height * 4, 0);
        let level = &mut texels[start..];
        let columns = width.div_ceil(4);
        let block_bytes = self.block_bytes() as usize;
        for (at, block) in bytes.chunks_exact(block_bytes).enumerate() {
            let [x, y] = [at % columns * 4, at / columns * 4];
            let mut texel = [[0; 4]; 16];
            match self {
                Self::Bc1 => self.color_half(block, &mut texel),
                Self::Bc2 => {
                    self.color_half(&block[8..], &mut texel);
                    let alpha = u64::from_le_bytes(block[..8].try_into().expect("8 bytes"));
                    for (at, texel) in texel.iter_mut().enumerate() {
                        texel[3] = ((alpha >> (4 * at)) & 0xF) as u8 * 17;
                    }
                }
                Self::Bc3 => {
                    self.color_half(&block[8..], &mut texel);
                    let alphas = Self::alphas(block[0], block[1]);
                    let mut indices = [0; 8];
                    indices[..6].copy_from_slice(&block[2..8]);
                    let indices = u64::from_le_bytes(indices);
                    for (at, texel) in texel.iter_mut().enumerate() {
                        texel[3] = alphas[((indices >> (3 * at)) & 7) as usize];
                    }
                }
                Self::Rgba8 => unreachable!("RGBA8 holds no blocks"),
            }
            for row in 0..4.min(height - y) {
                for column in 0..4.min(width - x) {
                    let to = ((y + row) * width + x + column) * 4;
                    level[to..to + 4].copy_from_slice(&texel[row * 4 + column]);
                }
            }
        }
    }

    /// Writes the colors of a block's color half `half` into `texel`, each texel's of its
    /// 2-bit index, the first the top left, row after row.
    fn color_half(self, half: &[u8], texel: &mut [[u8; 4]; 16]) {
        let endpoint = |at: usize| u16::from_le_bytes([half[at], half[at + 1]]);
        let colors = self.colors(endpoint(0), endpoint(2));
        let indices = u32::from_le_bytes(half[4..8].try_into().expect("4 bytes"));
        for (at, texel) in texel.iter_mut().enumerate() {
            *texel = colors[((indices >> (2 * at)) & 3) as usize];
        }
    }

    /// The four colors of the endpoints `first` and `second`, of 5:6:5 bits: the two, then the
    /// two between at a third and two thirds; or, of a BC1 block whose first is at most its
    /// second, their mean and a transparent black.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a mean of channels of 8 bits fits 8 bits"
    )]
    fn colors(self, first: u16, second: u16) -> BlockColors {
        let endpoint = |color: u16| {
            let codes = [color >> 11, (color >> 5) & 0x3F, color & 0x1F].map(u32::from);
            [0, 1, 2].map(|at| widen(codes[at], CHANNEL_BITS[at]))
        };
        let [a, b] = [endpoint(first), endpoint(second)];
        let mix = |weights: [u32; 2]| {
            let total = weights[0] + weights[1];
            let channel = |at: usize| (a[at] * weights[0] + b[at] * weights[1] + total / 2) / total;
            [0, 1, 2].map(channel).map(|channel| channel as u8)
        };
        let opaque = |[red, green, blue]: [u8; 3]| [red, green, blue, 255];
        if self == Self::Bc1 && first <= second {
            [
                opaque(mix([1, 0])),
                opaque(mix([0, 1])),
                opaque(mix([1, 1])),
                [0; 4],
            ]
        } else {
            [mix([1, 0]), mix([0, 1]), mix([2, 1]), mix([1, 2])].map(opaque)
        }
    }

    /// A BC3 block's eight alphas of its endpoints `first` and `second`.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a mean of alphas of 8 bits fits 8 bits"
    )]
    fn alphas(first: u8, second: u8) -> [u8; 8] {
        let [a, b] = [first, second].map(u32::from);
        let mix = |steps: u32, at: u32| ((a * (steps - at) + b * at + steps / 2) / steps) as u8;
        if first > second {
            [
                first,
                second,
                mix(7, 1),
                mix(7, 2),
                mix(7, 3),
                mix(7, 4),
                mix(7, 5),
                mix(7, 6),
            ]
        } else {
            [
                first,
                second,
                mix(5, 1),
                mix(5, 2),
                mix(5, 3),
                mix(5, 4),
                0,
                255,
            ]
        }
    }

    /// Appends to `bytes` a level of `size` texels of `texels`, sRGB red, green, blue and alpha,
    /// rows from the top, in this format: `decode`'s inverse, in integers, so every OS writes the
    /// same bytes. A block's color half is fitted in the codes' space, as `decode` mixes codes:
    /// one color by the endpoints whose mix gives each channel nearest, as stb_dxt's tables of
    /// one color; others by the corners of their box along the diagonal their covariance picks,
    /// as van Waveren and Castaño's real-time encoder does, then refitted by least squares, as
    /// stb_dxt's `RefineBlock`, while that lowers the error, each texel taking its nearest color.
    /// A BC1 block takes its three colors and transparent black when a texel's alpha is under
    /// 128; a BC2's alpha is each texel's nearest of 4 bits; a BC3's the better of its eight
    /// values between the alphas' extremes and its six between those past 0 and 255.
    pub fn encode(self, size: UVec2, texels: &[u8], bytes: &mut Vec<u8>) {
        let [width, height] = size.to_array().map(|side| side as usize);
        assert_eq!(texels.len(), width * height * 4, "a level's texels");
        if self == Self::Rgba8 {
            bytes.extend_from_slice(texels);
            return;
        }
        for y in (0..height).step_by(4) {
            for x in (0..width).step_by(4) {
                let block = TexelBlock::of(texels, [width, height], [x, y]);
                match self {
                    Self::Bc1 => {}
                    Self::Bc2 => bytes.extend(block.explicit_alpha()),
                    Self::Bc3 => bytes.extend(block.alpha_half()),
                    Self::Rgba8 => unreachable!("RGBA8 holds no blocks"),
                }
                bytes.extend(ColorTexels::of(self, &block).half());
            }
        }
    }
}

/// The 8-bit value of an endpoint's channel `code` of `bits` bits, its high bits repeated.
const fn widen(code: u32, bits: u32) -> u32 {
    (code << (8 - bits)) | (code >> (2 * bits - 8))
}

mod color_texels;
mod texel_block;

#[cfg(test)]
mod tests;
