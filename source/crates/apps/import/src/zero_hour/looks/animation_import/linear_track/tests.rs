use super::*;

fn frames<const N: usize>(values: &[[f32; N]]) -> Vec<u32> {
    LinearTrack::of((0..).zip(values.iter().copied())).frames
}

/// Of `a a a a b` at frames 0 to 4, frames 1 and 2 lie between two keys equal to them, and
/// frame 3 turns to `b`: 0, 3 and 4 stay. One key keeps itself, two equal keys keep both, the
/// first and the last, and a key of `-0.0` between two of `0.0` differs from both in its
/// sign's bit and stays. A value of two floats is equal by both.
#[test]
fn a_track_keeps_its_ends_and_each_key_that_differs_from_a_neighbour() {
    let [a, b] = [[1.0], [2.0]];
    let track = LinearTrack::of([(0, a), (1, a), (2, a), (3, a), (4, b)]);
    assert_eq!(track.frames, [0, 3, 4]);
    assert_eq!(track.values, [a, a, b]);
    assert_eq!(LinearTrack::of([(7, a)]).frames, [7]);
    assert_eq!(frames(&[a, a]), [0, 1]);
    assert_eq!(frames(&[a, a, a]), [0, 2]);
    assert_eq!(frames(&[a, b, a]), [0, 1, 2]);
    assert_eq!(frames(&[[0.0], [-0.0], [0.0]]), [0, 1, 2]);
    assert_eq!(frames(&[[0.0, 1.0], [0.0, 1.0], [0.0, 1.0]]), [0, 2]);
    assert_eq!(frames(&[[0.0, 1.0], [0.0, 2.0], [0.0, 1.0]]), [0, 1, 2]);
}

#[test]
#[should_panic(expected = "a track has a key")]
fn a_track_of_no_key_is_a_logic_error() {
    LinearTrack::<1>::of([]);
}
