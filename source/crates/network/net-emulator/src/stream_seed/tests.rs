use std::collections::BTreeSet;

use super::*;

/// A child's seed is the next word of its parent's generator: of seed 0, the first two words
/// of Vigna's `splitmix64.c`, so the first child draws as `SplitMix64::new` of the first,
/// the second as of the second, and the parent's own stream goes on at the third.
#[test]
fn a_child_takes_the_next_word_of_its_parent() {
    let mut root = StreamSeed::new(0);
    let children = [root.split(), root.split()];
    let seeds = [0xE220_A839_7B1D_CDAF_u64, 0x6E78_9E6A_A1B9_65F4];
    for (child, seed) in children.into_iter().zip(seeds) {
        assert_eq!(
            child.into_rng().next_u64(),
            SplitMix64::new(seed).next_u64()
        );
    }
    assert_eq!(root.into_rng().next_u64(), 0x06C4_5D18_8009_454F);
}

/// The streams of neighbouring runs share no draw: of each seed from 0 to 15, the root's
/// four children, each child's two children and the root's own stream draw 64 words each,
/// 16 × 13 × 64 = 13,312 in all, and no two are equal. Seeds a constant or a count apart on
/// one generator, as `seed + 1` and `seed ^ 0x9E37_79B9_7F4A_7C15`, share all but one.
#[test]
fn the_streams_of_neighbouring_seeds_share_no_draw() {
    let mut words = BTreeSet::new();
    let mut draw = |seed: StreamSeed| {
        let mut rng = seed.into_rng();
        words.extend((0..64).map(|_| rng.next_u64()));
    };
    for seed in 0..16 {
        let mut root = StreamSeed::new(seed);
        for _ in 0..4 {
            let mut child = root.split();
            draw(child.split());
            draw(child.split());
            draw(child);
        }
        draw(root);
    }
    assert_eq!(words.len(), 16 * 13 * 64);

    let shared = |a: u64, b: u64| {
        let words = |seed| {
            let mut rng = SplitMix64::new(seed);
            (0..64).map(|_| rng.next_u64()).collect::<BTreeSet<_>>()
        };
        words(a).intersection(&words(b)).count()
    };
    assert_eq!(shared(0, 0x9E37_79B9_7F4A_7C15), 63);
    assert_eq!(shared(2, 2 ^ 0x9E37_79B9_7F4A_7C15), 63);
}
