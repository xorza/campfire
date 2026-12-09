use crate::texture_format::texel_block::TexelBlock;
use crate::texture_format::{CHANNEL_BITS, TextureFormat, widen};

/// The least squares refits of a color half's endpoints, as stb_dxt's high quality mode runs two.
const REFITS: usize = 2;

/// The texels a block's color half colors: in `format`, which of the block's texels take a
/// color, and whether the others inside take transparent black, as a BC1 block's of alpha under
/// 128 do when it has one.
#[derive(Debug)]
pub(super) struct ColorTexels<'a> {
    format: TextureFormat,
    block: &'a TexelBlock,
    colored: [bool; 16],
    punch: bool,
}

/// A color half: its endpoints of 5:6:5 bits, in the order of its mode, its texels' indices,
/// 2 bits each, and its error, the sum of the squared differences of red, green and blue from
/// the texels it colors.
#[derive(Debug, Clone, Copy)]
struct ColorFit {
    first: u16,
    second: u16,
    indices: u32,
    error: u64,
}

impl<'a> ColorTexels<'a> {
    /// The texels of `block` a color half of `format` colors.
    pub(super) fn of(format: TextureFormat, block: &'a TexelBlock) -> Self {
        let clear = |at: usize| block.texels[at][3] < 128;
        let punch = format == TextureFormat::Bc1 && block.inside().any(clear);
        let colored = std::array::from_fn(|at| block.inside[at] && !(punch && clear(at)));
        Self {
            format,
            block,
            colored,
            punch,
        }
    }

    /// The color half: of no colored texel, endpoints 0; of one color, `one_color`'s; of more,
    /// `range_fit`'s.
    pub(super) fn half(&self) -> [u8; 8] {
        let mut texels = self.colored().map(|at| self.block.texels[at]);
        let fit = match texels.next() {
            None => self.fit([0, 0]),
            Some(one) if texels.all(|texel| texel[..3] == one[..3]) => self.one_color(one),
            Some(_) => self.range_fit(),
        };
        let mut half = [0; 8];
        half[..2].copy_from_slice(&fit.first.to_le_bytes());
        half[2..4].copy_from_slice(&fit.second.to_le_bytes());
        half[4..].copy_from_slice(&fit.indices.to_le_bytes());
        half
    }

    /// The places of its colored texels.
    fn colored(&self) -> impl Iterator<Item = usize> + '_ {
        (0..16).filter(|&at| self.colored[at])
    }

    /// The fit of texels all of `color`'s red, green and blue: each channel's endpoints the pair
    /// whose third color, a third of the way or, beside transparent texels, the mean, is nearest
    /// it, as stb_dxt's tables of one color give, the lower codes on a tie.
    fn one_color(&self, color: [u8; 4]) -> ColorFit {
        let [near, far] = if self.punch { [1, 1] } else { [2, 1] };
        let total = near + far;
        let mut pair = [[0; 3]; 2];
        for (at, bits) in CHANNEL_BITS.into_iter().enumerate() {
            let target = u32::from(color[at]);
            let codes = (0..1 << bits).flat_map(|a| (0..1 << bits).map(move |b| [a, b]));
            let [a, b] = codes
                .min_by_key(|&[a, b]| {
                    let mix = (widen(a, bits) * near + widen(b, bits) * far + total / 2) / total;
                    mix.abs_diff(target)
                })
                .expect("codes");
            [pair[0][at], pair[1][at]] = [a, b];
        }
        self.fit(pair.map(pack))
    }

    /// The range fit of texels of more than one color: the corners of their box, the channel of
    /// the widest range rising and each other rising with it or falling as its covariance with it
    /// is negative, then each least squares refit that lowers the error.
    fn range_fit(&self) -> ColorFit {
        let value = |at: usize, channel: usize| i64::from(self.block.texels[at][channel]);
        let mut low = [i64::MAX; 3];
        let mut high = [i64::MIN; 3];
        let mut sums = [0; 3];
        let mut count = 0;
        for at in self.colored() {
            count += 1;
            for channel in 0..3 {
                low[channel] = low[channel].min(value(at, channel));
                high[channel] = high[channel].max(value(at, channel));
                sums[channel] += value(at, channel);
            }
        }
        let widest = (0..3)
            .rev()
            .max_by_key(|&channel| high[channel] - low[channel])
            .expect("three channels");
        for channel in (0..3).filter(|&channel| channel != widest) {
            let products: i64 = self
                .colored()
                .map(|at| value(at, widest) * value(at, channel))
                .sum();
            if count * products < sums[widest] * sums[channel] {
                (low[channel], high[channel]) = (high[channel], low[channel]);
            }
        }
        let corner = |values: [i64; 3]| {
            pack([0, 1, 2].map(|channel| nearest_code(values[channel], 1, CHANNEL_BITS[channel])))
        };
        let mut fit = self.fit([corner(high), corner(low)]);
        for _ in 0..REFITS {
            match self.refit(fit) {
                Some(next) if next.error < fit.error => fit = next,
                _ => break,
            }
        }
        fit
    }

    /// The fit of the endpoints that least squares gives for `fit`'s indices, each channel's
    /// nearest codes; none when its indices weigh both endpoints alike in every texel, which fixes
    /// no pair.
    fn refit(&self, fit: ColorFit) -> Option<ColorFit> {
        let three = self.format == TextureFormat::Bc1 && fit.first <= fit.second;
        let (total, between) = if three { (2, [1, 1]) } else { (3, [2, 1]) };
        let weights = [[total, 0], [0, total], between, [1, 2]];
        let (mut aa, mut bb, mut ab) = (0_i64, 0_i64, 0_i64);
        let (mut ax, mut bx) = ([0_i64; 3], [0_i64; 3]);
        for at in self.colored() {
            let [a, b] = weights[((fit.indices >> (2 * at)) & 3) as usize];
            (aa, bb, ab) = (aa + a * a, bb + b * b, ab + a * b);
            for channel in 0..3 {
                let x = i64::from(self.block.texels[at][channel]);
                ax[channel] += a * x;
                bx[channel] += b * x;
            }
        }
        let determinant = aa * bb - ab * ab;
        if determinant == 0 {
            return None;
        }
        let endpoint = |num: [i64; 3]| {
            pack([0, 1, 2].map(|channel| {
                nearest_code(total * num[channel], determinant, CHANNEL_BITS[channel])
            }))
        };
        let first = endpoint([0, 1, 2].map(|c| bb * ax[c] - ab * bx[c]));
        let second = endpoint([0, 1, 2].map(|c| aa * bx[c] - ab * ax[c]));
        Some(self.fit([first, second]))
    }

    /// The fit of the endpoints `pair`, ordered as the block's mode needs: beside transparent
    /// texels the lower first, for three colors and transparent black, else the higher first, for
    /// four; each colored texel takes its nearest opaque color, the lowest index on a tie, and
    /// each other inside texel transparent black.
    fn fit(&self, pair: [u16; 2]) -> ColorFit {
        let [low, high] = [pair[0].min(pair[1]), pair[0].max(pair[1])];
        let [first, second] = if self.punch { [low, high] } else { [high, low] };
        let colors = self.format.colors(first, second);
        let (mut indices, mut error) = (0, 0);
        for at in self.block.inside() {
            let index = if self.colored[at] {
                let texel = self.block.texels[at];
                let (index, distance) = (0..4)
                    .filter(|&index| colors[index][3] == u8::MAX)
                    .map(|index| {
                        let distance: u64 = (0..3)
                            .map(|c| u64::from(colors[index][c].abs_diff(texel[c])).pow(2))
                            .sum();
                        (index, distance)
                    })
                    .min_by_key(|&(_, distance)| distance)
                    .expect("an opaque color");
                error += distance;
                index
            } else {
                3
            };
            indices |= u32::try_from(index).expect("2 bits") << (2 * at);
        }
        ColorFit {
            first,
            second,
            indices,
            error,
        }
    }
}

/// The code of `bits` bits whose widened value is nearest `num / den`, `den` positive, the lower
/// on a tie: a value past either end takes that end's code.
fn nearest_code(num: i64, den: i64, bits: u32) -> u32 {
    debug_assert!(den > 0, "a positive denominator");
    (0..1 << bits)
        .min_by_key(|&code| (i64::from(widen(code, bits)) * den - num).unsigned_abs())
        .expect("codes")
}

/// The endpoint of red, green and blue codes of 5, 6 and 5 bits.
fn pack([red, green, blue]: [u32; 3]) -> u16 {
    u16::try_from((red << 11) | (green << 5) | blue).expect("5:6:5 bits")
}
