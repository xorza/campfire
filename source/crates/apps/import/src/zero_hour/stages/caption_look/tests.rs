use super::*;

#[test]
fn the_captions_look_is_the_retail_files() {
    let ui = InGameUiIni {
        caption_at: [10, 340],
        ..InGameUiIni::default()
    };
    let language = LanguageIni {
        caption_speed: 1,
        caption_delay_ms: 750,
        caption_points: NonZeroU8::new(14),
    };
    // A letter each other frame, 1800 / 2 a minute; 10 / 800 = 0.0125 and 340 / 600; the alpha
    // falls by 10 × (1 + 2 + … + 6) = 210 over the frames 10 to 69, then by 7 a frame, so 45
    // more take 7: 76 frames, 2533 ms.
    let look = of(&ui, &language);
    let expected = CaptionLook {
        at: [Num::int(1) / Num::int(80), Num::int(17) / Num::int(30)],
        points: NonZeroU8::new(14).unwrap(),
        color: [200, 200, 30, 255],
        lines: LINES,
        letters_per_min: NonZeroU16::new(900).unwrap(),
        delay_ms: 750,
        blink_ms: NonZeroU32::new(333).unwrap(),
        fade_ms: 2533,
    };
    assert_eq!(look, expected);
    // A language of no font takes the game's points, and one of no letter's wait types each
    // frame's.
    let plain = of(&ui, &LanguageIni::default());
    assert_eq!(
        (plain.points.get(), plain.letters_per_min.get()),
        (12, 1800)
    );
}
