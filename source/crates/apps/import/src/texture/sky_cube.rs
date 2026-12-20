use campfire_client_files::{ImageShape, Ktx2Image, TextureFormat};

use crate::texture::dds_file::DdsFile;

/// A sky's five pictures as the one cube a match draws (02-engine-core.md, A map's sky is a cube of
/// six pictures): each side mirrored, as the camera sees it from inside, and a black floor.
#[derive(Debug)]
pub(crate) struct SkyCube {
    format: TextureFormat,
    side: u32,
    levels: Vec<Vec<u8>>,
}

/// The texels of a side of a block.
const BLOCK_SIDE: u32 = 4;

impl SkyCube {
    /// The cube of the pictures of its box's north, east, south, west and top, each as it shows
    /// from outside the box, of the levels of at least a whole block they all hold, each block of
    /// them mirrored with no loss; none of pictures not all squares of one size and one format.
    pub(crate) fn of(pictures: &[DdsFile<'_>; 5]) -> Option<Self> {
        let [north, east, south, west, top] = pictures;
        let (format, size) = (north.format(), north.size());
        let alike = |side: &DdsFile<'_>| side.format() == format && side.size() == size;
        if size.x != size.y || !pictures.iter().all(alike) {
            return None;
        }
        let held = pictures.iter().map(|side| side.levels().len()).min()?;
        // A level of a block or more of a side.
        let whole = (size.x / BLOCK_SIDE).ilog2() + 1;
        let held = held.min(usize::try_from(whole).expect("few levels"));
        let levels = (0..held).map(|level| {
            let width = size.x >> level;
            let floor = Self::floor(format).repeat((width / BLOCK_SIDE).pow(2) as usize);
            let mut faces = Vec::with_capacity(floor.len() * 6);
            // The cube's +X, −X, +Y, −Y, +Z and −Z; the box's north lies towards −X.
            for side in [
                Some(south),
                Some(north),
                Some(top),
                None,
                Some(west),
                Some(east),
            ] {
                match side {
                    Some(side) => Self::mirror(format, width, side.levels()[level], &mut faces),
                    None => faces.extend_from_slice(&floor),
                }
            }
            faces
        });
        Some(Self {
            format,
            side: size.x,
            levels: levels.collect(),
        })
    }

    /// Its KTX2 file.
    pub(crate) fn ktx2(&self) -> Vec<u8> {
        let levels: Vec<&[u8]> = self.levels.iter().map(Vec::as_slice).collect();
        Ktx2Image {
            format: self.format,
            shape: ImageShape::Cube,
            width: self.side,
            height: self.side,
            levels: &levels,
        }
        .encode()
    }

    /// A block of opaque black.
    fn floor(format: TextureFormat) -> Vec<u8> {
        let color = [0; 8];
        match format {
            TextureFormat::Bc1 => color.to_vec(),
            TextureFormat::Bc2 => [[0xFF; 8], color].concat(),
            // Both ends of the alpha whole, and each texel the first.
            TextureFormat::Bc3 => [[0xFF, 0xFF, 0, 0, 0, 0, 0, 0], color].concat(),
            TextureFormat::Rgba8 => unreachable!("a DDS holds blocks"),
        }
    }

    /// Adds to `out` the `blocks` of a picture of `width` texels, mirrored left to right.
    fn mirror(format: TextureFormat, width: u32, blocks: &[u8], out: &mut Vec<u8>) {
        let block = format
            .level_bytes(BLOCK_SIDE, BLOCK_SIDE)
            .expect("a block's bytes");
        for row in blocks.chunks_exact(block * (width / BLOCK_SIDE) as usize) {
            for block in row.chunks_exact(block).rev() {
                let (alpha, color) = block.split_at(block.len() - 8);
                match format {
                    TextureFormat::Bc1 => {}
                    // A row's two bytes hold 4 bits of each texel, the first lowest.
                    TextureFormat::Bc2 => {
                        for &[left, right] in alpha.as_chunks().0 {
                            out.extend([right, left].map(|pair: u8| pair.rotate_left(4)));
                        }
                    }
                    // Two ends, then 3 bits of each texel, 12 of a row, the first lowest.
                    TextureFormat::Bc3 => {
                        out.extend_from_slice(&alpha[..2]);
                        let mut bytes = [0; 8];
                        bytes[..6].copy_from_slice(&alpha[2..]);
                        let texels = u64::from_le_bytes(bytes);
                        let mirrored = (0..16).fold(0, |mirrored, at| {
                            mirrored | (((texels >> (3 * (at ^ 3))) & 0b111) << (3 * at))
                        });
                        out.extend_from_slice(&mirrored.to_le_bytes()[..6]);
                    }
                    TextureFormat::Rgba8 => unreachable!("a DDS holds blocks"),
                }
                // Two colors, then a byte of each row, 2 bits of each texel, the first lowest.
                out.extend_from_slice(&color[..4]);
                out.extend(color[4..].iter().map(|row| {
                    ((row & 0b11) << 6) | ((row & 0b1100) << 2) | ((row >> 2) & 0b1100) | (row >> 6)
                }));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::texture::dds_file::samples::dds;

    /// The texels of `blocks`, of `side` texels a side, each row mirrored.
    fn mirrored(format: TextureFormat, side: u32, blocks: &[u8]) -> Vec<u8> {
        let texels = decoded(format, side, blocks);
        let rows = texels.chunks_exact(side as usize * 4);
        rows.flat_map(|row| row.as_chunks::<4>().0.iter().rev().flatten().copied())
            .collect()
    }

    fn decoded(format: TextureFormat, side: u32, blocks: &[u8]) -> Vec<u8> {
        let mut texels = Vec::new();
        format.decode([side; 2].into(), blocks, &mut texels);
        texels
    }

    #[test]
    fn a_sky_s_sides_are_mirrored_onto_a_cube_of_a_black_floor() {
        // Sides of 8 × 8 texels, 4 blocks, and three levels below: a cube keeps the levels of 8 and
        // of 4 texels. Each block's bytes are drawn of its side's seed, so its texels all differ.
        for (four_cc, format, block) in [
            (*b"DXT1", TextureFormat::Bc1, 8_usize),
            (*b"DXT3", TextureFormat::Bc2, 16),
            (*b"DXT5", TextureFormat::Bc3, 16),
        ] {
            let data = |seed: u32| -> Vec<u8> {
                let mut state = seed;
                let mut byte = || {
                    state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    state.to_le_bytes()[3]
                };
                (0..block * (4 + 1 + 1 + 1)).map(|_| byte()).collect()
            };
            let pictures = [1, 2, 3, 4, 5].map(data);
            let files = pictures.each_ref().map(|data| dds(four_cc, 8, 8, 4, data));
            let cube =
                SkyCube::of(&files.each_ref().map(|file| DdsFile::read(file).unwrap())).unwrap();
            assert_eq!((cube.side, cube.levels.len()), (8, 2));
            for (level, side, at) in [(0, 8, 0..4), (1, 4, 4..5)] {
                let len = block * (at.end - at.start);
                let blocks = at.start * block..at.end * block;
                let faces: Vec<_> = (cube.levels[level].chunks_exact(len))
                    .map(|face| decoded(format, side, face))
                    .collect();
                let of =
                    |picture: usize| mirrored(format, side, &pictures[picture][blocks.clone()]);
                let floor = [0, 0, 0, 255].repeat((side * side) as usize);
                assert_eq!(faces, [of(2), of(0), of(4), floor, of(3), of(1)]);
                assert_ne!(of(0), decoded(format, side, &pictures[0][blocks.clone()]));
            }
        }
    }

    #[test]
    fn a_sky_of_sides_not_alike_is_none() {
        let small = dds(*b"DXT1", 4, 4, 1, &[0; 8]);
        let large = dds(*b"DXT1", 8, 8, 1, &[0; 32]);
        let other = dds(*b"DXT5", 4, 4, 1, &[0; 16]);
        let oblong = dds(*b"DXT1", 8, 4, 1, &[0; 16]);
        let of = |four: &[u8], top: &[u8]| {
            let sides = [four, four, four, four, top];
            SkyCube::of(&sides.map(|file| DdsFile::read(file).unwrap())).is_some()
        };
        assert!(of(&small, &small));
        assert!(!of(&small, &large));
        assert!(!of(&small, &other));
        assert!(!of(&oblong, &oblong));
    }
}
