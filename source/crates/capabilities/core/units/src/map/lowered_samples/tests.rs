use std::collections::BTreeMap;
use std::sync::Arc;

use campfire_codec::Binary;
use campfire_geometry::internals::KernelScene;
use campfire_math::Num;

use super::*;
use crate::map::ground::{CellSplit, Ground};
use crate::map::map_space::MapSpace;

fn low(index: u32, height: u8) -> LoweredSample {
    LoweredSample { index, height }
}

/// The list of `samples` lowered at once.
fn of(samples: &[LoweredSample]) -> LoweredSamples {
    let mut lowered = LoweredSamples::default();
    lowered.lower(&mut samples.to_vec());
    lowered
}

#[test]
fn samples_lower_to_the_lowest_each_once_in_order_and_decode_only_so() {
    let mut lowered = of(&[low(5, 3), low(2, 4)]);
    let before = lowered.clone();
    // 5 lower, 7 past the last and twice, 2 no lower, 0 before the first.
    lowered.lower(&mut [low(5, 1), low(7, 2), low(2, 6), low(0, 5), low(7, 1)]);
    let held = lowered.iter().copied().collect::<Vec<_>>();
    assert_eq!(held, [low(0, 5), low(2, 4), low(5, 1), low(7, 1)]);
    assert_eq!(
        Binary::decode::<LoweredSamples>(&Binary::encode(&lowered)).ok(),
        Some(lowered.clone())
    );
    // A snapshot of samples out of order, or of one twice, fails to decode.
    for samples in [vec![low(5, 1), low(2, 4)], vec![low(2, 4), low(2, 1)]] {
        let bytes = Binary::encode(&samples);
        assert!(Binary::decode::<LoweredSamples>(&bytes).is_err());
    }
    // The list lowers each sample of the one before as far or further, and of itself and of
    // none; the one before lacks 0 and 7, and a list that holds 5 at 2, above 1, falls short.
    assert!(lowered.lowers_each_of(&before));
    assert!(lowered.lowers_each_of(&lowered));
    assert!(lowered.lowers_each_of(&LoweredSamples::default()));
    assert!(!before.lowers_each_of(&lowered));
    let short = of(&[low(0, 5), low(2, 4), low(5, 2), low(7, 1)]);
    assert!(!short.lowers_each_of(&lowered));
    assert!(lowered.lowers_each_of(&short));
    // A restore holds samples of the map's grid, 3 × 3 here, each below the map's 4 there:
    // the sample 8 at 3 passes, 9 is past the grid, 8 at 4 is no lower, and a map of no grid
    // holds none.
    let grid = HeightGrid::new([Num::ZERO; 2], Num::ONE, Num::ONE, 3, vec![4; 9]).unwrap();
    let ground = Ground::new(grid, CellSplit::ZeroTwo, None).unwrap();
    let mut world = World::new();
    world.insert_resource(MapBook {
        space: Arc::new(MapSpace::Planar(ground)),
        ..MapBook::default()
    });
    let checked = [low(8, 3), low(9, 3), low(8, 4)]
        .map(|sample| of(&[sample]).check(&world, Entity::PLACEHOLDER));
    assert_eq!(checked, [true, false, false]);
    world.insert_resource(MapBook::default());
    assert!(!of(&[low(0, 0)]).check(&world, Entity::PLACEHOLDER));
    assert!(of(&[]).check(&world, Entity::PLACEHOLDER));
}

#[test]
fn a_merge_of_samples_holds_the_lowest_of_each_as_a_map_of_them_does() {
    // 200 steps of up to 6 samples each, of indices below 12 and heights below 8, merged into
    // one list against a map of each index to its lowest height; each list lowers each before
    // it.
    let mut scene = KernelScene::new(7);
    let mut lowered = LoweredSamples::default();
    let mut lowest = BTreeMap::<u32, u8>::new();
    for _ in 0..200 {
        let mut samples: Vec<LoweredSample> = (0..scene.below(7))
            .map(|_| {
                let index = u32::try_from(scene.below(12)).unwrap();
                low(index, u8::try_from(scene.below(8)).unwrap())
            })
            .collect();
        for sample in &samples {
            let held = lowest.entry(sample.index).or_insert(sample.height);
            *held = (*held).min(sample.height);
        }
        let before = lowered.clone();
        lowered.lower(&mut samples);
        let held: Vec<LoweredSample> = lowered.iter().copied().collect();
        let expected: Vec<LoweredSample> = lowest
            .iter()
            .map(|(&index, &height)| low(index, height))
            .collect();
        assert_eq!(held, expected);
        assert!(lowered.lowers_each_of(&before));
    }
}
