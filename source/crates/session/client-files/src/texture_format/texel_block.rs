use crate::texture_format::TextureFormat;

/// A block of a level to encode: its texels of sRGB red, green, blue and alpha, the first the
/// top left, row after row, and which of them lie inside the level, the rest cut off by its edge.
#[derive(Debug)]
pub(super) struct TexelBlock {
    pub(super) texels: [[u8; 4]; 16],
    pub(super) inside: [bool; 16],
}

/// A BC3 block's alpha half: its endpoints, its texels' indices, 3 bits each, and its error, the
/// sum of the squared differences from the texels' alphas.
#[derive(Debug, Clone, Copy)]
struct AlphaFit {
    first: u8,
    second: u8,
    indices: u64,
    error: u64,
}

impl TexelBlock {
    /// The block of `level`, `width` by `height` texels of sRGB red, green, blue and alpha, rows
    /// from the top, whose top left texel is at `x`, `y`.
    pub(super) fn of(level: &[u8], [width, height]: [usize; 2], [x, y]: [usize; 2]) -> Self {
        let mut block = Self {
            texels: [[0; 4]; 16],
            inside: [false; 16],
        };
        for row in 0..4.min(height - y) {
            for column in 0..4.min(width - x) {
                let from = ((y + row) * width + x + column) * 4;
                block.texels[row * 4 + column] = level[from..from + 4].try_into().expect("4 bytes");
                block.inside[row * 4 + column] = true;
            }
        }
        block
    }

    /// The places of its texels inside the level.
    pub(super) fn inside(&self) -> impl Iterator<Item = usize> + '_ {
        (0..16).filter(|&at| self.inside[at])
    }

    /// Its BC2 alpha: each inside texel's nearest of 4 bits, `(alpha + 8) / 17`, as 17 is odd and
    /// no alpha ties.
    pub(super) fn explicit_alpha(&self) -> [u8; 8] {
        self.inside()
            .map(|at| u64::from((u16::from(self.texels[at][3]) + 8) / 17) << (4 * at))
            .sum::<u64>()
            .to_le_bytes()
    }

    /// Its BC3 alpha half: the better of the endpoints of its inside alphas' extremes, for eight
    /// values, and those of its alphas past 0 and 255, for six and 0 and 255, eight on a tie.
    pub(super) fn alpha_half(&self) -> [u8; 8] {
        let alphas = || self.inside().map(|at| self.texels[at][3]);
        let [low, high] = [alphas().min(), alphas().max()].map(|alpha| alpha.expect("a texel"));
        let eight = self.alpha_fit(high, low);
        let between = || alphas().filter(|&alpha| alpha != 0 && alpha != u8::MAX);
        let fit = match (between().min(), between().max()) {
            (Some(low), Some(high)) => {
                let six = self.alpha_fit(low, high);
                if six.error < eight.error { six } else { eight }
            }
            _ => eight,
        };
        let mut half = [0; 8];
        half[0] = fit.first;
        half[1] = fit.second;
        half[2..].copy_from_slice(&fit.indices.to_le_bytes()[..6]);
        half
    }

    /// The alpha half of the endpoints `first` and `second`, each inside texel taking its
    /// nearest value, the lowest index on a tie.
    fn alpha_fit(&self, first: u8, second: u8) -> AlphaFit {
        let values = TextureFormat::alphas(first, second);
        let (mut indices, mut error) = (0, 0);
        for at in self.inside() {
            let alpha = self.texels[at][3];
            let (index, distance) = (0_u64..)
                .zip(values)
                .map(|(index, value)| (index, u64::from(value.abs_diff(alpha)).pow(2)))
                .min_by_key(|&(_, distance)| distance)
                .expect("eight values");
            indices |= index << (3 * at);
            error += distance;
        }
        AlphaFit {
            first,
            second,
            indices,
            error,
        }
    }
}
