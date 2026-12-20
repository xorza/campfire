use super::*;
use crate::ktx2_image::{ImageShape, Ktx2Image};

const THREE: NonZeroU32 = NonZeroU32::new(3).unwrap();

#[test]
fn a_texture_takes_its_first_levels_the_largest_first() {
    // 8 × 4 texels: levels of 128, 32 and 8 bytes, each of its number.
    let numbered = |level: u32| [u8::try_from(level).unwrap(); 4];
    let texture =
        TextureLevels::of_ktx2(&TextureLevels::ktx2(UVec2::new(8, 4), 4, numbered), THREE).unwrap();
    assert_eq!((texture.size(), texture.levels()), (UVec2::new(8, 4), 3));
    let expected: Vec<u8> = [(0, 128), (1, 32), (2, 8)]
        .into_iter()
        .flat_map(|(level, len)| vec![level; len])
        .collect();
    assert_eq!(
        texture,
        TextureLevels::new(UVec2::new(8, 4), THREE, expected)
    );
    assert_eq!(texture.level(1), [1; 32]);
    assert_eq!(texture.level(2), [2; 8]);
    // BC1 blocks of 8 × 4 texels, endpoints 0 and indices 0, decode to opaque black at each
    // level, the last cut to 2 × 1 texels of one block.
    let blocks = [16, 8, 8, 8].map(|len| vec![0; len]);
    let blocks: Vec<&[u8]> = blocks.iter().map(Vec::as_slice).collect();
    let bc1 = Ktx2Image {
        format: TextureFormat::Bc1,
        shape: ImageShape::Flat,
        width: 8,
        height: 4,
        levels: &blocks,
    };
    let bc1 = TextureLevels::of_ktx2(&bc1.encode(), THREE).unwrap();
    let black: Vec<u8> = [0, 0, 0, 255].repeat(32 + 8 + 2);
    assert_eq!(bc1, TextureLevels::new(UVec2::new(8, 4), THREE, black));
    // Another format, too few levels, a file cut short, or no KTX2 at all, give none.
    let mut other = TextureLevels::ktx2(UVec2::new(8, 4), 4, numbered);
    other[12] = 37;
    assert_eq!(
        TextureLevels::of_ktx2(&other, THREE),
        Err(TextureLevelsError::Format(37))
    );
    let two = TextureLevels::of_ktx2(&TextureLevels::ktx2(UVec2::new(8, 4), 2, numbered), THREE);
    assert_eq!(two, Err(TextureLevelsError::Levels { held: 2, wanted: 3 }));
    let mut cut = TextureLevels::ktx2(UVec2::new(8, 4), 4, numbered);
    cut.truncate(cut.len() - 1);
    assert_eq!(
        TextureLevels::of_ktx2(&cut, THREE),
        Err(TextureLevelsError::Short)
    );
    assert_eq!(
        TextureLevels::of_ktx2(b"no", THREE),
        Err(TextureLevelsError::NotKtx2)
    );
}

#[test]
fn every_truncation_of_a_ktx2_file_is_refused_and_no_flip_panics() {
    // A file is untrusted: each byte cut short is refused, and each byte flipped, of its
    // sizes, its index and its texels, is refused or reads levels that hold their bytes.
    let numbered = |level: u32| [u8::try_from(level).unwrap(); 4];
    let bytes = TextureLevels::ktx2(UVec2::new(8, 4), 4, numbered);
    TextureLevels::of_ktx2(&bytes, THREE).unwrap();
    for at in 0..bytes.len() {
        let short = if at < IDENTIFIER.len() {
            TextureLevelsError::NotKtx2
        } else {
            TextureLevelsError::Short
        };
        assert_eq!(
            TextureLevels::of_ktx2(&bytes[..at], THREE).err(),
            Some(short),
            "truncated to {at} bytes"
        );
        for flip in [0x01, 0x80, 0xFF] {
            let mut flawed = bytes.clone();
            flawed[at] ^= flip;
            if let Ok(texture) = TextureLevels::of_ktx2(&flawed, THREE) {
                for level in 0..texture.levels() {
                    assert_eq!(
                        Some(texture.level(level).len()),
                        TextureLevels::level_len(texture.size(), level),
                        "byte {at} ^ {flip:#x}"
                    );
                }
            }
        }
    }
    // The largest sides of a file give a level of 2⁶⁴ − 2³³ + 1 texels, four bytes each, past
    // a `usize`: none, as the decode refuses.
    assert_eq!(TextureLevels::level_len(UVec2::splat(u32::MAX), 0), None);
    assert_eq!(TextureLevels::level_len(UVec2::new(8, 4), 1), Some(32));
}

#[test]
#[should_panic(expected = "a level holds the bytes of its 4 × 2 texels")]
fn a_file_of_a_level_a_byte_short_is_never_written() {
    // 8 × 4 texels of RGBA: 128 bytes, then 32 for 4 × 2, of which the second holds 31.
    let levels = [vec![0; 128], vec![0; 31]];
    let levels: Vec<&[u8]> = levels.iter().map(Vec::as_slice).collect();
    let image = Ktx2Image {
        format: TextureFormat::Rgba8,
        shape: ImageShape::Flat,
        width: 8,
        height: 4,
        levels: &levels,
    };
    drop(image.encode());
}
