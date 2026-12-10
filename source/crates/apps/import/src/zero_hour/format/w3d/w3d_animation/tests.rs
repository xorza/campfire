use super::*;
use crate::zero_hour::format::w3d::w3d_animation::samples::{
    bit_channel, channel, compressed, raw, timed,
};
use crate::zero_hour::format::w3d::w3d_chunks::samples::chunk;

fn read(bytes: &[u8]) -> Result<W3dAnimation, W3dError> {
    W3dAnimation::read(W3dChunks::of(bytes).next().unwrap().unwrap())
}

fn frames(count: u32) -> FrameCount {
    FrameCount::new(count).unwrap()
}

/// A header's frames are 1 to 65,536 and its rate is not 0, raw and compressed alike: a count a
/// frame past the most, and the largest a file can state, are refused with the count, before a
/// channel is read, and no frame or no rate is no timing.
#[test]
fn a_header_states_frames_the_format_keys_and_a_rate() {
    // Past the two chunk heads, a header is its version, its two names of 16 bytes and its
    // frames, at 52; then a raw one's rate, of 4 bytes, and a compressed one's, of 2.
    let stating = |compressed_header: bool, frames: u32, rate: u8| {
        let mut bytes = if compressed_header {
            compressed("a", "b", 1, 0, &[])
        } else {
            raw("a", "b", 1, &[])
        };
        bytes[52..56].copy_from_slice(&frames.to_le_bytes());
        bytes[56] = rate;
        read(&bytes).map(|animation| (animation.frames.get(), animation.rate.get()))
    };
    for compressed_header in [false, true] {
        assert_eq!(
            stating(compressed_header, 65_537, 30),
            Err(W3dError::Frames(65_537))
        );
        assert_eq!(
            stating(compressed_header, u32::MAX, 30),
            Err(W3dError::Frames(u32::MAX))
        );
        assert_eq!(stating(compressed_header, 65_536, 30), Ok((65_536, 30)));
        assert_eq!(stating(compressed_header, 1, 1), Ok((1, 1)));
        assert_eq!(stating(compressed_header, 0, 30), Err(W3dError::Timing));
        assert_eq!(stating(compressed_header, 1, 0), Err(W3dError::Timing));
    }
    assert_eq!(FrameCount::MOST, 65_536);
    assert_eq!((frames(1).last(), frames(65_536).last()), (0, 65_535));
}

/// A raw channel's key frames are its own, the frame before its first and the frame after its
/// last, within the animation's, however many frames the animation states: of one value at
/// frame 2 in 65,536 frames, 1 to 3; of three from frame 0 in 3 frames, 0 to 2, as no frame
/// comes before 0 or past the last; of one at frame 5 in 3 frames, none, and at frame 3, the
/// last frame, 2, which comes before it.
#[test]
fn a_raw_channels_key_frames_are_its_own_and_one_on_each_side() {
    let key_frames = |first, values: &[f32], count| {
        let animation = read(&raw("a", "b", count, &[channel(1, 0, 1, first, values)])).unwrap();
        let keys = animation.pivots[&1].moves[0].as_ref().unwrap();
        keys.key_frames(animation.frames)
    };
    assert_eq!(key_frames(2, &[7.0], 65_536), [1, 2, 3]);
    assert_eq!(key_frames(0, &[7.0, 8.0, 9.0], 3), [0, 1, 2]);
    assert_eq!(key_frames(65_535, &[7.0], 65_536), [65_534, 65_535]);
    assert_eq!(key_frames(5, &[7.0], 3), Vec::<u32>::new());
    assert_eq!(key_frames(3, &[7.0], 3), [2]);
}

/// A visibility channel's hidden runs come from its bits and its default: shown, hidden, shown
/// from frame 10, over 100 frames, hides frame 11 alone where the frames outside it are shown,
/// and three runs where they are hidden, 0 to 10, 11 to 12 and 13 to 100. Bits past the
/// animation's frames hide nothing: over 12 frames the run ends at 12, and over 11, none.
#[test]
fn a_visibility_channels_hidden_runs_follow_its_bits_and_its_default() {
    let channel = |default| VisibilityChannel {
        first: 10,
        count: 3,
        default,
        bits: vec![0b101],
    };
    assert_eq!(channel(true).hidden_runs(frames(100)), [[11, 12]]);
    assert_eq!(
        channel(false).hidden_runs(frames(100)),
        [[0, 10], [11, 12], [13, 100]]
    );
    assert_eq!(channel(true).hidden_runs(frames(12)), [[11, 12]]);
    assert_eq!(
        channel(true).hidden_runs(frames(11)),
        Vec::<[u32; 2]>::new()
    );
    assert_eq!(channel(false).hidden_runs(frames(5)), [[0, 5]]);
    // Hidden bits beside hidden frames outside them are one run.
    let hidden = VisibilityChannel {
        first: 1,
        count: 2,
        default: false,
        bits: vec![0],
    };
    assert_eq!(hidden.hidden_runs(frames(65_536)), [[0, 65_536]]);
}

#[test]
fn a_raw_animation_reads_a_key_each_frame_wraps_its_last_and_refuses_what_it_cannot_convert() {
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let turns = [
        0.0, 0.0, 0.0, 1.0, //
        0.0, 0.0, half, half, //
        0.0, 0.0, 1.0, 0.0, //
        0.0, 0.0, half, -half,
    ];
    // Pivot 1 moves along x at frames 1 and 2, its first channel replaced by its second, and
    // turns each frame; pivot 2 is hidden at frame 1 alone, shown outside its frames.
    let bytes = raw(
        "Man_Run",
        "Man_SKL",
        4,
        &[
            channel(1, 0, 1, 0, &[9.0, 9.0, 9.0, 9.0]),
            channel(1, 0, 1, 1, &[1.0, 2.0]),
            channel(1, 6, 4, 0, &turns),
            bit_channel(2, 1, &[false, true], true),
        ],
    );
    let animation = read(&bytes).unwrap();
    assert_eq!(
        (animation.name.as_str(), animation.hierarchy.as_str()),
        ("man_skl.man_run", "man_skl")
    );
    assert_eq!((animation.frames.get(), animation.rate.get()), (4, 30));
    assert_eq!(animation.pivots.keys().copied().collect::<Vec<_>>(), [1, 2]);
    let pivot = &animation.pivots[&1];
    let along_x = pivot.moves[0].as_ref().unwrap();
    assert!(pivot.moves[1].is_none() && pivot.moves[2].is_none());
    // Its frames 1 and 2, and one on each side; a frame outside the channel's moves none.
    assert_eq!(along_x.key_frames(frames(4)), [0, 1, 2, 3]);
    let moves = (0..4).map(|frame| along_x.move_at(frame));
    assert_eq!(moves.collect::<Vec<_>>(), [0.0, 1.0, 2.0, 0.0]);
    let turn = pivot.turn.as_ref().unwrap();
    assert_eq!(turn.turn_at(1), [0.0, 0.0, half, half]);
    assert_eq!(turn.turn_at(3), [0.0, 0.0, half, -half]);
    let visibility = animation.pivots[&2].visibility.as_ref().unwrap();
    let shown = (0..4).map(|frame| visibility.shown(frame));
    assert_eq!(shown.collect::<Vec<_>>(), [true, false, true, true]);
    // Hidden at frame 1 alone: one run, 1 to 2.
    assert_eq!(visibility.hidden_runs(frames(4)), [[1, 2]]);
    // Shown at frame 2 alone, hidden outside its frame: two runs, 0 to 2 and 3 to 5.
    let gaps = VisibilityChannel {
        first: 2,
        count: 1,
        default: false,
        bits: vec![1],
    };
    assert_eq!(gaps.hidden_runs(frames(5)), [[0, 2], [3, 5]]);
    // An animation before version 3.0 counts its pivots from the one past the root.
    let mut old = bytes;
    old[16..20].copy_from_slice(&0x0002_0000_u32.to_le_bytes());
    let keys = read(&old).unwrap().pivots.into_keys().collect::<Vec<_>>();
    assert_eq!(keys, [2, 3]);
    // The floats the exporter wrote past a channel's frames are skipped.
    let mut long = channel(1, 2, 1, 0, &[5.0, 6.0]);
    long.extend(7.0_f32.to_le_bytes());
    long[4] += 4;
    let along_z = read(&raw("a", "b", 2, &[long])).unwrap().pivots[&1].moves[2]
        .clone()
        .unwrap();
    assert_eq!([along_z.move_at(0), along_z.move_at(1)], [5.0, 6.0]);
    // An Euler turn; a move of two floats a key; a last frame before the first; no frame.
    let refused = |channels: &[Vec<u8>], frames| read(&raw("a", "b", frames, channels));
    assert_eq!(
        refused(&[channel(1, 3, 1, 0, &[0.0])], 1),
        Err(W3dError::Channel { kind: 3, len: 1 })
    );
    assert_eq!(
        refused(&[channel(1, 0, 2, 0, &[0.0, 0.0])], 1),
        Err(W3dError::Channel { kind: 0, len: 2 })
    );
    let mut backwards = channel(1, 0, 1, 2, &[0.0]);
    backwards[10..12].copy_from_slice(&1_u16.to_le_bytes());
    assert_eq!(
        refused(&[backwards], 4),
        Err(W3dError::ChannelEnds { first: 2, last: 1 })
    );
    assert_eq!(refused(&[], 0), Err(W3dError::Timing));
}

#[test]
fn a_time_coded_animation_is_linear_between_its_keys_and_holds_its_last() {
    let [first, second] = [[0.0, 0.0, 0.0, 1.0], [1.0, 0.0, 0.0, 0.0]];
    let along_y = timed(1, 1, 1, &[(0, &[0.0]), (4, &[2.0]), (6, &[3.0])]);
    let turns = timed(1, 6, 4, &[(0x8000_0000, &first), (5, &second)]);
    let animation = read(&compressed("Man_Die", "Man_SKL", 10, 0, &[along_y, turns])).unwrap();
    assert_eq!(animation.name, "man_skl.man_die");
    let pivot = &animation.pivots[&1];
    let along_y = pivot.moves[1].as_ref().unwrap();
    // Its keys' frames.
    assert_eq!(along_y.key_frames(frames(10)), [0, 4, 6]);
    // Frame 2 is half of 0 to 4: 0 + (2 − 0) · 2 / 4 = 1; frame 5 half of 4 to 6: 2 + (3 − 2) · 1 /
    // 2 = 2.5; past frame 6 the last key holds.
    let moves = [2, 4, 5, 6, 9].map(|frame| along_y.move_at(frame));
    assert_eq!(moves, [1.0, 2.0, 2.5, 3.0, 3.0]);
    // The first key's step is never read.
    let turn = pivot.turn.as_ref().unwrap();
    assert_eq!(turn.key_frames(frames(10)), [0, 5]);
    assert_eq!(turn.turn_at(0), first);
    assert_eq!([turn.turn_at(5), turn.turn_at(9)], [second, second]);
    // A key may fall on the last frame, 5 of 6.
    let last = timed(1, 0, 1, &[(0, &[0.0]), (5, &[1.0])]);
    let at_last = read(&compressed("a", "b", 6, 0, &[last])).unwrap();
    let keys = at_last.pivots[&1].moves[0].as_ref().unwrap();
    assert_eq!(keys.key_frames(frames(6)), [0, 5]);
    // A step past the first key; keys not from frame 0, not rising, or past the last frame, and
    // none; adaptive delta; a time-coded visibility channel.
    let refused = |flavor, channels: &[Vec<u8>]| read(&compressed("a", "b", 10, flavor, channels));
    let keys = |keys: &[(u32, &[f32])]| vec![timed(1, 0, 1, keys)];
    assert_eq!(
        refused(0, &keys(&[(0, &[0.0]), (0x8000_0003, &[1.0])])),
        Err(W3dError::Step)
    );
    for bad in [
        &[(1, &[0.0][..])][..],
        &[(0, &[0.0][..]), (0, &[1.0][..])][..],
        &[(0, &[0.0][..]), (10, &[1.0][..])][..],
        &[][..],
    ] {
        assert_eq!(refused(0, &keys(bad)), Err(W3dError::TimeCodes), "{bad:?}");
    }
    assert_eq!(refused(1, &[]), Err(W3dError::Flavor(1)));
    assert_eq!(
        refused(0, &[chunk(0x0283, false, &[])]),
        Err(W3dError::TimedVisibility)
    );
}
