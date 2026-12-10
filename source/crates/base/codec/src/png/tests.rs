use miniz_oxide::inflate::decompress_to_vec_zlib;

use super::*;
use crate::error::RgbaImageError;

/// A file of `width` by `height` and the header's last five bytes `format`, holding the
/// chunks `chunks` after its header and before its end.
fn file(width: u32, height: u32, format: [u8; 5], chunks: &[([u8; 4], &[u8])]) -> Vec<u8> {
    let mut file = SIGNATURE.to_vec();
    let mut header = [0; 13];
    header[..4].copy_from_slice(&width.to_be_bytes());
    header[4..8].copy_from_slice(&height.to_be_bytes());
    header[8..].copy_from_slice(&format);
    Png::chunk(&mut file, *b"IHDR", &header);
    for &(kind, data) in chunks {
        Png::chunk(&mut file, kind, data);
    }
    Png::chunk(&mut file, *b"IEND", &[]);
    file
}

/// The bytes of `hex`, two digits each.
fn bytes(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap())
        .collect()
}

#[test]
fn an_image_writes_as_a_png_and_reads_back_whole() {
    // Two by two: red, green, blue, and a white half seen through.
    let image = RgbaImage::new(
        2,
        2,
        vec![
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 128,
        ],
    )
    .unwrap();
    // A size of no pixel, or pixels short of four bytes of each, is no image.
    assert_eq!(RgbaImage::new(0, 2, Vec::new()), Err(RgbaImageError::Empty));
    let short = RgbaImage::new(2, 2, vec![0; 15]);
    let found = RgbaImageError::Pixels {
        expected: 16,
        found: 15,
    };
    assert_eq!(short, Err(found));
    let file = Png::encode(&image);
    assert_eq!(&file[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(Png::decode(&file).unwrap(), image);
    // Each row is filtered by the one above: its type byte is 2, and the second row's each
    // byte its difference from the byte above, wrapped: blue less red is 0 - 255 = 1, 0, 255,
    // 0, and the half white less green 255, 0, 255, 128 - 255 = 129.
    let idat = &file[8 + 25 + 8..file.len() - 12 - 4];
    let rows = decompress_to_vec_zlib(idat).unwrap();
    let second = [FILTER_UP, 1, 0, 255, 0, 255, 0, 255, 129];
    assert_eq!(rows[9..], second);
    assert_eq!(rows[0], FILTER_UP);
    // Incompressible pixels past one `IDAT`'s most go in more than one, and read back.
    let mut seed = 7_u32;
    let noise: Vec<u8> = (0..600 * 600 * 4)
        .map(|_| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (seed >> 16).to_le_bytes()[0]
        })
        .collect();
    let noise = RgbaImage::new(600, 600, noise).unwrap();
    let file = Png::encode(&noise);
    let idats = file.windows(4).filter(|window| window == b"IDAT").count();
    assert_eq!(idats, 2);
    assert_eq!(Png::decode(&file).unwrap(), noise);
}

#[test]
fn a_file_another_encoder_wrote_reads_with_each_filter() {
    // Three by two pixels of `at * 37 % 251`, written by the `png` crate 0.18.1, one file for
    // each of PNG's five filters: none, sub, up, average and Paeth.
    let pixels: Vec<u8> = (0..24_u32)
        .map(|at| u8::try_from(at * 37 % 251).unwrap())
        .collect();
    let head = "89504e470d0a1a0a0000000d49484452000000030000000208060000009d74661a";
    let end = "0000000049454e44ae426082";
    let idats = [
        "0000002349444154789c636050f5ca9fb2f31e876e50f91c8683cf044ca3ea979c7c27619b04007f570a7b485e6522",
        "0000001c49444154789c636450f5ca9f3265ca4c2098c278f09980299006730190c70c3a6db40f4d",
        "0000001d49444154789c636250f5ca9fb2f31e876e50f91ca683078f810098020093040ddc4d8a119b",
        "0000002449444154789c636650f5ca9fb27ce7c5c7df3866301fbcf2fadf860dbaab576fd8b00100aad40e949a5353c1",
        "0000001e49444154789c636150f5ca9f3265ca4c2098c272f0e0b16333671e0353009f7c0e485e50905f",
    ];
    for idat in idats {
        let image = Png::decode(&bytes(&format!("{head}{idat}{end}"))).unwrap();
        assert_eq!((image.width(), image.height()), (3, 2));
        assert_eq!(image.pixels(), pixels, "{idat}");
    }
    // PNG's CRC of `IEND`, the last four bytes of every file.
    assert_eq!(Png::crc(b"IEND"), 0xae42_6082);
    // Paeth's estimate 15 lies on the up-left byte, 20 on the up, 20 on the left.
    assert_eq!(Png::paeth(10, 20, 15), 15);
    assert_eq!(Png::paeth(10, 20, 10), 20);
    assert_eq!(Png::paeth(20, 10, 10), 20);
}

#[test]
fn what_breaks_the_format_or_holds_no_rgba_is_refused() {
    let rgba = [8, 6, 0, 0, 0];
    // One pixel, its row of no filter.
    let deflated = compress_to_vec_zlib(&[0, 1, 2, 3, 4], 1);
    let pixel: &[u8] = &deflated;
    let good = file(1, 1, rgba, &[(*b"tEXt", b"a\0b"), (*b"IDAT", pixel)]);
    assert_eq!(Png::decode(&good).unwrap().pixels(), [1, 2, 3, 4]);
    let mut wrong_crc = good.clone();
    let last = wrong_crc.len() - 13;
    wrong_crc[last] ^= 1;
    let bad_filter = compress_to_vec_zlib(&[5, 1, 2, 3, 4], 1);
    let short_row = compress_to_vec_zlib(&[0, 1, 2, 3], 1);
    let cases = [
        (b"not a png".to_vec(), PngError::NotPng),
        (good[..good.len() - 1].to_vec(), PngError::Truncated),
        (good[..good.len() - 12].to_vec(), PngError::Truncated),
        (wrong_crc, PngError::WrongCrc),
        (
            file(1, 1, [8, 2, 0, 0, 0], &[(*b"IDAT", pixel)]),
            PngError::NotRgba,
        ),
        (
            file(1, 1, [16, 6, 0, 0, 0], &[(*b"IDAT", pixel)]),
            PngError::NotRgba,
        ),
        (
            file(1, 1, [8, 6, 0, 0, 1], &[(*b"IDAT", pixel)]),
            PngError::NotRgba,
        ),
        (file(MAX_SIDE + 1, 1, rgba, &[]), PngError::TooLarge),
        (
            file(1, 1, rgba, &[(*b"PLTE", &[0, 0, 0]), (*b"IDAT", pixel)]),
            PngError::Malformed,
        ),
        (
            file(1, 1, rgba, &[(*b"IDAT", &bad_filter)]),
            PngError::BadPixels,
        ),
        (
            file(1, 1, rgba, &[(*b"IDAT", &short_row)]),
            PngError::BadPixels,
        ),
        (
            file(1, 1, rgba, &[(*b"IDAT", b"no zlib")]),
            PngError::BadPixels,
        ),
        (
            file(0, 1, rgba, &[(*b"IDAT", &short_row[..0])]),
            PngError::BadPixels,
        ),
    ];
    for (file, error) in cases {
        assert_eq!(Png::decode(&file), Err(error), "{error:?}");
    }
    // A file whose first chunk is no header.
    let mut headless = SIGNATURE.to_vec();
    Png::chunk(&mut headless, *b"IDAT", pixel);
    assert_eq!(Png::decode(&headless), Err(PngError::Malformed));
    // A width of none is no image, once its no rows inflate.
    let empty = compress_to_vec_zlib(&[0], 1);
    let none_wide = file(0, 1, rgba, &[(*b"IDAT", &empty)]);
    assert_eq!(
        Png::decode(&none_wide),
        Err(PngError::Image(RgbaImageError::Empty))
    );
}
