use super::*;

#[test]
fn a_time_is_written_as_the_milliseconds_of_the_games_frames() {
    // 1 ms is ⌈0.03⌉ = 1 frame, 33 ms; 2,000 ms are 60 frames, 2,000; a time below 0 is
    // refused.
    assert_eq!(of_ms(1), Ok(33));
    assert_eq!(of_ms(2000), Ok(2000));
    assert_eq!(of_ms(-1), Err(TimeError::Negative));
    // A real time rounds the same: 1 ms and 0.5 ms are 1 frame, 33 ms; 1,001 ms are
    // ⌈30.03⌉ = 31 frames, 1,033 ms. Below 0 is refused; a time not finite, or of 2³¹ frames
    // and past, holds no `Int` of frames.
    assert_eq!([of_duration(1.0), of_duration(0.5)], [Ok(33), Ok(33)]);
    assert_eq!(of_duration(1001.0), Ok(1033));
    assert_eq!(of_duration(-0.5), Err(TimeError::Negative));
    for past in [f32::NAN, f32::INFINITY, 1e11] {
        assert_eq!(of_duration(past), Err(TimeError::PastInt), "{past}");
    }
}

#[test]
fn a_wait_ends_at_the_first_frame_past_its_real_frames() {
    // 5,000 ms are 150 frames, past which the 151st ends it, ⌊151 × 100 / 3⌋ = 5,033 ms; 1,001
    // ms are 30.03 frames, ended by the 31st, 1,033 ms; no time ends at the first frame, 33 ms.
    // Below 0 is refused; a time not finite, or of 2³¹ frames and past, holds no `Int`.
    assert_eq!(of_wait(5000.0), Ok(5033));
    assert_eq!(of_wait(1001.0), Ok(1033));
    assert_eq!(of_wait(0.0), Ok(33));
    assert_eq!(of_wait(-0.5), Err(TimeError::Negative));
    for past in [f32::NAN, f32::INFINITY, 1e11] {
        assert_eq!(of_wait(past), Err(TimeError::PastInt), "{past}");
    }
}

#[test]
fn a_count_is_its_whole_frames() {
    // 20,000 ms are 600 frames, 20,000 ms; 1,001 ms are 30.03 frames, of which a count keeps 30,
    // 1,000 ms; 33 ms are 0.99 frames, a count of none. Below 0 is refused; a time not finite,
    // or of 2³² frames and past, holds no `UnsignedInt`.
    assert_eq!(of_count(20_000.0), Ok(20_000));
    assert_eq!(of_count(1001.0), Ok(1000));
    assert_eq!(of_count(33.0), Ok(0));
    assert_eq!(of_count(-0.5), Err(TimeError::Negative));
    for past in [f32::NAN, f32::INFINITY, 2e11] {
        assert_eq!(of_count(past), Err(TimeError::PastInt), "{past}");
    }
}

#[test]
#[expect(
    clippy::lossy_float_literal,
    reason = "71,582,784 and 71,582,792 are multiples of 8, which an f32 of 2²⁶ to 2²⁷ holds exactly"
)]
fn a_build_time_is_its_frames_in_milliseconds_within_the_games_int() {
    // 5 s is 150 frames, ⌊150 × 100 / 3⌋ = 5,000 ms; 0.1 s is 3 frames, 100 ms. 71,582,784 s
    // is 2,147,483,520 frames, the most an `f32` holds below 2³¹, ⌊2,147,483,520 × 100 / 3⌋
    // = 71,582,784,000 ms; 71,582,792 s, the next time an `f32` holds, is 2³¹ frames, past
    // the game's `Int`, and gives none, as what is not a time at all does.
    let windup = |seconds| of_build_seconds(seconds).ok();
    assert_eq!(windup(5.0), Some(5000));
    assert_eq!(windup(0.1), Some(100));
    assert_eq!(windup(0.0), Some(0));
    assert_eq!(windup(71_582_784.0), Some(71_582_784_000));
    for refused in [71_582_792.0, f32::MAX, -1.0, f32::NAN, f32::INFINITY] {
        assert_eq!(windup(refused), None, "{refused}");
    }
}
