use super::*;

#[test]
fn a_block_decodes_its_endpoints_the_colors_between_and_its_alpha() {
    // Endpoints of 5:6:5: red 31, green 0, blue 0 is 255, 0, 0; red 0, green 63, blue 16 is
    // 0, 255, 132, 16 widened to 0b10000_100. A third of the way: (2 · 255 + 0 + 1) / 3 = 170
    // red, (0 + 255 + 1) / 3 = 85 green, (0 + 132 + 1) / 3 = 44 blue; two thirds: 85, 170,
    // (264 + 1) / 3 = 88.
    let red = 0xF800_u16;
    let green = 0x07F0_u16;
    let four = TextureFormat::Bc3.colors(red, green);
    assert_eq!(
        four,
        [
            [255, 0, 0, 255],
            [0, 255, 132, 255],
            [170, 85, 44, 255],
            [85, 170, 88, 255]
        ]
    );
    // A BC1 block's first endpoint at most its second: the mean rounded, (255 + 1) / 2 =
    // 128, 128 and 66, then transparent; a BC1 block of the order before gives four.
    let three = TextureFormat::Bc1.colors(green, red);
    assert_eq!(three[2], [128, 128, 66, 255]);
    assert_eq!(three[3], [0; 4]);
    assert_eq!(TextureFormat::Bc1.colors(red, green), four);

    // A BC1 block of 8 × 2 texels' first level is two blocks, each cut to two rows: the
    // first's indices 0, 1, 2, 3 along its first row, the second's 3 everywhere; its first
    // endpoint is the second's, so it gives three colors and a transparent black.
    let mut bytes = Vec::new();
    bytes.extend(red.to_le_bytes());
    bytes.extend(green.to_le_bytes());
    bytes.extend(0b11_10_01_00_u32.to_le_bytes());
    bytes.extend(red.to_le_bytes());
    bytes.extend(red.to_le_bytes());
    bytes.extend(u32::MAX.to_le_bytes());
    let mut texels = vec![9];
    TextureFormat::Bc1.decode(UVec2::new(8, 2), &bytes, &mut texels);
    assert_eq!(texels.len(), 1 + 8 * 2 * 4);
    let texel = |x: usize, y: usize| &texels[1 + (y * 8 + x) * 4..][..4];
    assert_eq!(texel(0, 0), four[0]);
    assert_eq!(texel(3, 0), four[3]);
    assert_eq!(texel(0, 1), four[0]);
    assert_eq!(texel(4, 0), [0; 4]);
    assert_eq!(texel(7, 1), [0; 4]);

    // A BC3 block: alphas 255 and 0 give eight, (255 · 6 + 3) / 7 = 219 the third; of 0 and
    // 255, six and 0 and 255, (255 + 2) / 5 = 51 the third. Its color half always gives
    // four colors.
    assert_eq!(
        TextureFormat::alphas(255, 0),
        [255, 0, 219, 182, 146, 109, 73, 36]
    );
    assert_eq!(
        TextureFormat::alphas(0, 255),
        [0, 255, 51, 102, 153, 204, 0, 255]
    );
    let mut block = vec![255, 0];
    // Texel 0's alpha index 2, texel 1's 7, the rest 0.
    block.extend([0b111_010, 0, 0, 0, 0, 0]);
    block.extend(green.to_le_bytes());
    block.extend(red.to_le_bytes());
    block.extend(0b11_u32.to_le_bytes());
    let mut texels = Vec::new();
    TextureFormat::Bc3.decode(UVec2::new(4, 4), &block, &mut texels);
    let reversed = TextureFormat::Bc3.colors(green, red);
    assert_eq!(
        texels[..4],
        [reversed[3][0], reversed[3][1], reversed[3][2], 219]
    );
    assert_eq!(texels[7], 36);
    assert_eq!(texels[11], 255);
    assert_eq!(texels[8..11], reversed[0][..3]);

    // A BC2 block's alpha: 4 bits each, 0xF is 255 and 0x5 is 85.
    let mut block = 0x5F_u64.to_le_bytes().to_vec();
    block.extend([0; 8]);
    let mut texels = Vec::new();
    TextureFormat::Bc2.decode(UVec2::new(1, 1), &block, &mut texels);
    assert_eq!(texels, [0, 0, 0, 255]);
    let mut texels = Vec::new();
    TextureFormat::Bc2.decode(UVec2::new(2, 1), &block, &mut texels);
    assert_eq!(texels[7], 85);
}

/// A level of `texels`, encoded in `format`.
fn encoded(format: TextureFormat, size: UVec2, texels: &[[u8; 4]]) -> Vec<u8> {
    let mut bytes = Vec::new();
    format.encode(size, texels.concat().as_slice(), &mut bytes);
    bytes
}

/// The texels of `bytes`, a level of `size` texels in `format`, decoded.
fn decoded(format: TextureFormat, size: UVec2, bytes: &[u8]) -> Vec<u8> {
    let mut texels = Vec::new();
    format.decode(size, bytes, &mut texels);
    texels
}

#[test]
fn a_level_encodes_to_blocks_that_decode_to_it() {
    let block = UVec2::new(4, 4);
    // The four colors of the endpoints red and green-blue, as the decode test works them out,
    // in turn along each row. Red and green both span 0 to 255, so red, the first, rises; green
    // and blue fall as it rises, their covariances with it negative (16 · 115600 < 2040², 16 ·
    // 59840 < 2040 · 1056), so the corners are 255, 0, 0 and 0, 255, 132, each a code exactly:
    // 0xF800 and 0x07F0, higher first for four colors, and each texel its own index, 0b11100100
    // for each row. No refit lowers an error of 0.
    let four = [
        [255, 0, 0, 255],
        [0, 255, 132, 255],
        [170, 85, 44, 255],
        [85, 170, 88, 255],
    ]
    .repeat(4);
    let bc1 = encoded(TextureFormat::Bc1, block, &four);
    assert_eq!(bc1, [0x00, 0xF8, 0xF0, 0x07, 0xE4, 0xE4, 0xE4, 0xE4]);
    assert_eq!(decoded(TextureFormat::Bc1, block, &bc1), four.concat());

    // A BC1 texel of alpha under 128, 0 or 100, is transparent black, so the block takes three
    // colors, its lower endpoint first: blue 0x001F, then red 0xF800. Red is index 1, blue 0,
    // and transparent 3: texels 0 to 3 are 1, 0, 3, 3, 0b11110001; 4 to 9 red, 10 to 15 blue.
    let (red, blue) = ([255, 0, 0, 255], [0, 0, 255, 255]);
    let (clear, faint) = ([0, 0, 0, 0], [9, 9, 9, 100]);
    let punched = [&[red, blue, clear, faint][..], &[red; 6], &[blue; 6]].concat();
    let bc1 = encoded(TextureFormat::Bc1, block, &punched);
    assert_eq!(bc1, [0x1F, 0x00, 0x00, 0xF8, 0xF1, 0x55, 0x05, 0x00]);
    let mut seen = punched;
    seen[3] = clear;
    assert_eq!(decoded(TextureFormat::Bc1, block, &bc1), seen.concat());
    // Alpha 128 is opaque and 127 transparent, the nearer of 255 and 0; a block of no opaque
    // texel is endpoints 0, three colors, and each texel index 3.
    let mut edge = [red; 16];
    edge[0][3] = 128;
    edge[1][3] = 127;
    let seen = decoded(
        TextureFormat::Bc1,
        block,
        &encoded(TextureFormat::Bc1, block, &edge),
    );
    assert_eq!(seen[..8], [red, clear].concat());
    let none = encoded(TextureFormat::Bc1, block, &[faint; 16]);
    assert_eq!(none, [0, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF]);

    // A level of 2 × 1 is one block cut to it: the texels past its edge take index 0, and its
    // two opaque colors take four, red first, its index 0, and blue 1.
    let cut = encoded(TextureFormat::Bc1, UVec2::new(2, 1), &[red, blue]);
    assert_eq!(cut, [0x00, 0xF8, 0x1F, 0x00, 0x04, 0, 0, 0]);
    assert_eq!(
        decoded(TextureFormat::Bc1, UVec2::new(2, 1), &cut),
        [red, blue].concat()
    );

    // A BC2 alpha is the nearest of 4 bits: 200 is (200 + 8) / 17 = 12, so 204; 255 is 15. The
    // color, black throughout, is the endpoints 0 and index 0.
    let mut texels = [[0, 0, 0, 0]; 16];
    texels[0][3] = 200;
    texels[1][3] = 255;
    let bc2 = encoded(TextureFormat::Bc2, block, &texels);
    assert_eq!(bc2, [[0xFC, 0, 0, 0, 0, 0, 0, 0], [0; 8]].concat());
    let alphas: Vec<u8> = decoded(TextureFormat::Bc2, block, &bc2)
        .into_iter()
        .skip(3)
        .step_by(4)
        .collect();
    assert_eq!(alphas[..3], [204, 255, 0]);

    // BC3 alphas 0, 255, 100 and 150, the rest 100: between the extremes, eight values from 255
    // to 0 miss 100 by 9 and 150 by 4, an error of 13 · 81 + 16; six from 100 to 150, with 0
    // and 255, hold each exactly. Texel 0 is index 6, texel 1 7, texel 3 1, the rest 0: 6 + 7 ·
    // 2³ + 1 · 2⁹ = 0x23E.
    let mut texels = [[0, 0, 0, 100]; 16];
    texels[0][3] = 0;
    texels[1][3] = 255;
    texels[3][3] = 150;
    let bc3 = encoded(TextureFormat::Bc3, block, &texels);
    assert_eq!(bc3, [[100, 150, 0x3E, 0x02, 0, 0, 0, 0], [0; 8]].concat());
    assert_eq!(decoded(TextureFormat::Bc3, block, &bc3), texels.concat());
    // Alphas 10, 250 and the rest 147: eight from 250 to 10 hold 147 exactly, (250 · 4 + 10 · 3
    // + 3) / 7, where six from 10 to 250 miss it by 7, so the eight stay.
    let mut texels = [[0, 0, 0, 147]; 16];
    texels[0][3] = 10;
    texels[1][3] = 250;
    let bc3 = encoded(TextureFormat::Bc3, block, &texels);
    assert_eq!(bc3[..2], [250, 10]);
    assert_eq!(decoded(TextureFormat::Bc3, block, &bc3), texels.concat());

    // RGBA8 is its texels.
    let rgba = encoded(TextureFormat::Rgba8, UVec2::new(2, 1), &[red, faint]);
    assert_eq!(rgba, [red, faint].concat());
}

#[test]
fn one_color_takes_the_endpoints_whose_mix_is_nearest() {
    // Grey 129: the nearest codes alone give red 132 and green 130. Red's first pair whose third
    // color is 129 is codes 8 and 31, (2 · 66 + 255 + 1) / 3; green's 25 and 46, (2 · 101 + 186
    // + 1) / 3. So endpoints 8, 25, 8 = 0x4328 and 31, 46, 31 = 0xFDDF, higher first, and each
    // texel index 3, a third of the way from the second.
    let block = UVec2::new(4, 4);
    let grey = [[129, 129, 129, 255]; 16];
    let bc1 = encoded(TextureFormat::Bc1, block, &grey);
    assert_eq!(bc1, [0xDF, 0xFD, 0x28, 0x43, 0xFF, 0xFF, 0xFF, 0xFF]);
    assert_eq!(decoded(TextureFormat::Bc1, block, &bc1), grey.concat());

    // Grey 4 beside a transparent texel takes three colors, whose mean of red codes 0 and 1 is
    // (0 + 8 + 1) / 2 = 4, and green's 0 and 2, (0 + 8 + 1) / 2: endpoints 0 then 1, 2, 1 =
    // 0x0841, texel 0 index 3 and the rest 2. With four colors no pair's third color is red or
    // blue 4, the first nearest (2 · 0 + 8 + 1) / 3 = 3, where green's codes 0 and 3 give 4.
    let mut punched = [[4, 4, 4, 255]; 16];
    punched[0] = [0; 4];
    let bc1 = encoded(TextureFormat::Bc1, block, &punched);
    assert_eq!(bc1, [0x00, 0x00, 0x41, 0x08, 0xAB, 0xAA, 0xAA, 0xAA]);
    assert_eq!(decoded(TextureFormat::Bc1, block, &bc1), punched.concat());
    let four = encoded(TextureFormat::Bc1, block, &[[4, 4, 4, 255]; 16]);
    assert_eq!(
        decoded(TextureFormat::Bc1, block, &four)[..4],
        [3, 4, 3, 255]
    );
}

#[test]
fn a_refit_moves_the_endpoints_toward_the_texels_between() {
    // Grey: white, black and 14 of 128. The box's corners give four greys, 255, 0, 170 and 85,
    // and each 128 takes 170, an error of 14 · 3 · 42². Least squares on those indices, white of
    // weights 3 and 0, black 0 and 3, 128 two and one, gives aa = 9 + 14 · 4 = 65, bb = 9 + 14
    // = 23, ab = 14 · 2 = 28, so a determinant of 65 · 23 − 28² = 711; the first endpoint
    // 3 · (23 · (3 · 255 + 28 · 128) − 28 · 14 · 128) / 711 = 149553 / 711 = 210.3, so red and
    // blue code 26, 214, and green 52, 211; the second below 0, so 0. Its greys 214 and 211,
    // 143 and 141, miss white by 41, 44 and 41 and 128 by 15, 13 and 15: an error of 5298 + 14 ·
    // 619, under the corners'. A second refit takes the same indices, so the same endpoints.
    // Endpoints 26, 52, 26 = 0xD69A and 0; white index 0, black 1, the rest 2.
    let mut texels = [[128, 128, 128, 255]; 16];
    texels[0] = [255; 4];
    texels[1] = [0, 0, 0, 255];
    let bc1 = encoded(TextureFormat::Bc1, UVec2::new(4, 4), &texels);
    assert_eq!(bc1, [0x9A, 0xD6, 0x00, 0x00, 0xA4, 0xAA, 0xAA, 0xAA]);

    // Red 1 and 2 both take code 0, so the corners are black twice, every texel index 0, and
    // least squares, its weights the same in each texel, fixes no pair: black stays.
    let mut texels = [[1, 0, 0, 255]; 16];
    texels[0][0] = 2;
    let bc1 = encoded(TextureFormat::Bc1, UVec2::new(4, 4), &texels);
    assert_eq!(bc1, [0; 8]);
}
