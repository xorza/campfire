use miniz_oxide::deflate::compress_to_vec_zlib;
use miniz_oxide::inflate::decompress_to_vec_zlib_with_limit;

use crate::error::PngError;
use crate::rgba_image::RgbaImage;

/// The PNG format of an image of 8-bit RGBA pixels, as a report's screenshot writes it
/// (02-engine-core.md, The screenshot is the frame the window shows).
#[derive(Debug)]
pub struct Png;

/// The file's first eight bytes, which every PNG starts with.
const SIGNATURE: [u8; 8] = *b"\x89PNG\r\n\x1a\n";

/// The longest side of an image it reads, the largest texture's side the GPUs a client runs on
/// hold: a header past it would have it inflate gigabytes.
const MAX_SIDE: u32 = 16_384;

/// The most bytes of compressed pixels one `IDAT` chunk it writes holds, as encoders split them.
const IDAT_LEN: usize = 1 << 20;

/// miniz's fastest level, which keeps a frame of a large window to one short hitch
/// (02-engine-core.md, The screenshot is the frame the window shows).
const LEVEL: u8 = 1;

/// PNG's filter of a scanline by the one above it, its type byte.
const FILTER_UP: u8 = 2;

/// The CRC-32 of each byte value, PNG's polynomial `0xedb8_8320` reflected.
const CRC_TABLE: [u32; 256] = {
    let mut table = [0; 256];
    let mut at = 0;
    while at < 256 {
        let mut crc = at as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 == 1 {
                0xedb8_8320 ^ (crc >> 1)
            } else {
                crc >> 1
            };
            bit += 1;
        }
        table[at] = crc;
        at += 1;
    }
    table
};

impl Png {
    /// The PNG file of `image`: each row filtered by the one above it and deflated at miniz's
    /// fastest level, as a frame of a large window takes tens of megabytes raw.
    pub fn encode(image: &RgbaImage) -> Vec<u8> {
        let row = image.row_len();
        let mut filtered = Vec::with_capacity((row + 1) * Self::len(image.height()));
        let mut above: Option<&[u8]> = None;
        for pixels in image.pixels().chunks_exact(row) {
            filtered.push(FILTER_UP);
            match above {
                Some(above) => filtered.extend(
                    (pixels.iter().zip(above)).map(|(&pixel, &above)| pixel.wrapping_sub(above)),
                ),
                None => filtered.extend_from_slice(pixels),
            }
            above = Some(pixels);
        }
        let deflated = compress_to_vec_zlib(&filtered, LEVEL);
        // Each chunk's length, type and CRC around its data: the header's 13 bytes, the pixels'
        // parts, and the end's none.
        let parts = deflated.len().div_ceil(IDAT_LEN);
        let len = SIGNATURE.len() + (12 + 13) + 12 * parts + deflated.len() + 12;
        let mut file = Vec::with_capacity(len);
        file.extend_from_slice(&SIGNATURE);
        let mut header = [0; 13];
        header[..4].copy_from_slice(&image.width().to_be_bytes());
        header[4..8].copy_from_slice(&image.height().to_be_bytes());
        // 8 bits a sample, colour type 6 (RGBA), deflate, adaptive filters, no interlace.
        header[8..].copy_from_slice(&[8, 6, 0, 0, 0]);
        Self::chunk(&mut file, *b"IHDR", &header);
        for part in deflated.chunks(IDAT_LEN) {
            Self::chunk(&mut file, *b"IDAT", part);
        }
        Self::chunk(&mut file, *b"IEND", &[]);
        debug_assert_eq!(file.len(), len);
        file
    }

    /// The image of the PNG file `bytes`, of 8-bit RGBA pixels with no interlace, each side at
    /// most `MAX_SIDE`; an error for a file that is no PNG, breaks its format, or holds pixels
    /// of another kind.
    pub fn decode(bytes: &[u8]) -> Result<RgbaImage, PngError> {
        let rest = bytes.strip_prefix(&SIGNATURE).ok_or(PngError::NotPng)?;
        let mut chunks = Chunks { rest };
        let (kind, header) = chunks.next().ok_or(PngError::Truncated)??;
        if kind != *b"IHDR" || header.len() != 13 {
            return Err(PngError::Malformed);
        }
        let side = |at: usize| u32::from_be_bytes(header[at..at + 4].try_into().expect("4 bytes"));
        let (width, height) = (side(0), side(4));
        if header[8..] != [8, 6, 0, 0, 0] {
            return Err(PngError::NotRgba);
        }
        if width > MAX_SIDE || height > MAX_SIDE {
            return Err(PngError::TooLarge);
        }
        let row = Self::len(width) * RgbaImage::PIXEL;
        let mut deflated = Vec::new();
        loop {
            let (kind, data) = chunks.next().ok_or(PngError::Truncated)??;
            match &kind {
                b"IDAT" => deflated.extend_from_slice(data),
                b"IEND" => break,
                // Another critical chunk is one it cannot read, as PNG's own rule has it; a
                // palette or a second header is no RGBA image's.
                [first, ..] if first.is_ascii_uppercase() => return Err(PngError::Malformed),
                _ => {}
            }
        }
        let expected = (row + 1) * Self::len(height);
        let filtered = decompress_to_vec_zlib_with_limit(&deflated, expected)
            .map_err(|_| PngError::BadPixels)?;
        if filtered.len() != expected {
            return Err(PngError::BadPixels);
        }
        let mut pixels = vec![0; row * Self::len(height)];
        for (y, line) in filtered.chunks_exact(row + 1).enumerate() {
            let (above, rows) = pixels.split_at_mut(y * row);
            let above = above
                .get(above.len().saturating_sub(row)..)
                .filter(|_| y > 0);
            Self::unfilter(line[0], &line[1..], above, &mut rows[..row])?;
        }
        Ok(RgbaImage::new(width, height, pixels)?)
    }

    /// Writes the chunk of `kind` holding `data`, its length and its CRC around it.
    fn chunk(file: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) {
        let len = u32::try_from(data.len()).expect("a chunk it writes is short");
        file.extend_from_slice(&len.to_be_bytes());
        let start = file.len();
        file.extend_from_slice(&kind);
        file.extend_from_slice(data);
        let crc = Self::crc(&file[start..]);
        file.extend_from_slice(&crc.to_be_bytes());
    }

    /// The row `filtered`, of the filter type `filter`, as its pixels into `out`, of the row
    /// `above` it, none for the first.
    fn unfilter(
        filter: u8,
        filtered: &[u8],
        above: Option<&[u8]>,
        out: &mut [u8],
    ) -> Result<(), PngError> {
        for at in 0..filtered.len() {
            let left = if at >= RgbaImage::PIXEL {
                out[at - RgbaImage::PIXEL]
            } else {
                0
            };
            let up = above.map_or(0, |above| above[at]);
            let up_left = match above {
                Some(above) if at >= RgbaImage::PIXEL => above[at - RgbaImage::PIXEL],
                _ => 0,
            };
            let predicted = match filter {
                0 => 0,
                1 => left,
                2 => up,
                3 => left.midpoint(up),
                4 => Self::paeth(left, up, up_left),
                _ => return Err(PngError::BadPixels),
            };
            out[at] = filtered[at].wrapping_add(predicted);
        }
        Ok(())
    }

    /// PNG's Paeth predictor: of the left, the up and the up-left byte, the one nearest
    /// `left + up - up_left`, ties to the left, then the up.
    fn paeth(left: u8, up: u8, up_left: u8) -> u8 {
        let estimate = i16::from(left) + i16::from(up) - i16::from(up_left);
        let distance = |byte: u8| (estimate - i16::from(byte)).abs();
        let (to_left, to_up, to_up_left) = (distance(left), distance(up), distance(up_left));
        if to_left <= to_up && to_left <= to_up_left {
            left
        } else if to_up <= to_up_left {
            up
        } else {
            up_left
        }
    }

    /// `count` as a length in memory, which a `u32` fits on each target the engine runs on.
    fn len(count: u32) -> usize {
        usize::try_from(count).expect("a u32 fits a usize")
    }

    /// The CRC-32 of `bytes`, as PNG computes it over a chunk's type and data.
    fn crc(bytes: &[u8]) -> u32 {
        let mut crc = u32::MAX;
        for &byte in bytes {
            crc = CRC_TABLE[usize::from((crc as u8) ^ byte)] ^ (crc >> 8);
        }
        !crc
    }
}

/// The chunks of a PNG file after its signature, each its type and its data, its CRC checked.
#[derive(Debug)]
struct Chunks<'a> {
    rest: &'a [u8],
}

impl<'a> Iterator for Chunks<'a> {
    type Item = Result<([u8; 4], &'a [u8]), PngError>;

    fn next(&mut self) -> Option<Self::Item> {
        let (len, rest) = self.rest.split_first_chunk::<4>()?;
        let len = Png::len(u32::from_be_bytes(*len));
        let Some((typed, rest)) = rest.split_at_checked(4 + len) else {
            return Some(Err(PngError::Truncated));
        };
        let Some((crc, rest)) = rest.split_first_chunk::<4>() else {
            return Some(Err(PngError::Truncated));
        };
        self.rest = rest;
        if Png::crc(typed) != u32::from_be_bytes(*crc) {
            return Some(Err(PngError::WrongCrc));
        }
        let (kind, data) = typed.split_at(4);
        Some(Ok((kind.try_into().expect("4 bytes"), data)))
    }
}

#[cfg(test)]
mod tests;
