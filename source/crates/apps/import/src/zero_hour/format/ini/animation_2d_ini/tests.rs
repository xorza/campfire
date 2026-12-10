use super::*;

#[test]
fn an_animation_reads_its_mode_delay_and_images_by_line_or_sequence() {
    // Disabled names its images one by one; Sparks by a sequence of 3 from `SCSpark`; Plain
    // names none of its own fields, a loop of no delay; a later Disabled replaces the first.
    let text = "Animation Disabled\n  AnimationMode = LOOP\n  AnimationDelay = 66\n\
        NumberImages = 2\n  Image = SCPLightning000\n  Image = SCPLightning001\nEnd\n\
        Animation Sparks\n  NumberImages = 3\n  ImageSequence = SCSpark\n\
        AnimationMode = Ping_Pong\nEnd\nAnimation Plain\nEnd\n";
    let mut animations = Animation2DIni::default();
    animations.read(text.as_bytes()).unwrap();
    let names = |names: &[&str]| {
        names
            .iter()
            .map(|&name| name.to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        animations.get("DISABLED"),
        Some(&IniAnimation {
            mode: Anim2dMode::Loop,
            delay_ms: 66,
            count: 2,
            images: names(&["SCPLightning000", "SCPLightning001"]),
        })
    );
    assert_eq!(
        animations.get("sparks"),
        Some(&IniAnimation {
            mode: Anim2dMode::PingPong,
            delay_ms: 0,
            count: 3,
            images: names(&["SCSpark000", "SCSpark001", "SCSpark002"]),
        })
    );
    assert_eq!(animations.get("plain"), Some(&IniAnimation::default()));
    assert_eq!(animations.get("none"), None);
    animations
        .read(b"Animation Disabled\n  AnimationDelay = 100\nEnd\n")
        .unwrap();
    assert_eq!(animations.get("disabled").unwrap().delay_ms, 100);
    // A count of 0, a sequence before its count, and a mode the game does not name fail.
    let fails = |text: &str| Animation2DIni::default().read(text.as_bytes()).unwrap_err();
    assert_eq!(
        fails("Animation A\n  NumberImages = 0\nEnd\n"),
        IniError::Range { line: 2 }
    );
    assert_eq!(
        fails("Animation A\n  ImageSequence = SCSpark\nEnd\n"),
        IniError::Range { line: 2 }
    );
    assert_eq!(
        fails("Animation A\n  AnimationMode = BOUNCE\nEnd\n"),
        IniError::NotListed { line: 2 }
    );
}
