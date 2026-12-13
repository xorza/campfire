use campfire_codec::Toml;

use super::*;

#[test]
fn a_raise_is_the_experience_to_the_level_so_many_levels_on_capped_at_the_last() {
    // Levels 2 at 100 and 3 at 300, the last. From level 1 at 30, a level more is 100 − 30 = 70,
    // and 5 more stop at the last, 300 − 30 = 270; from level 2 at 150, a level is 300 − 150 =
    // 150; at the last, or with 0 levels and the experience of its level held, none.
    let thresholds = Thresholds::new([100, 300].map(Num::int)).unwrap();
    let level = |level| Level::new(level).unwrap();
    let raise = |at, xp, levels| thresholds.view().raise(level(at), Num::int(xp), levels);
    assert_eq!(raise(1, 30, 1), Num::int(70));
    assert_eq!(raise(1, 30, 5), Num::int(270));
    assert_eq!(raise(2, 150, 1), Num::int(150));
    assert_eq!(raise(3, 300, 1), Num::ZERO);
    assert_eq!(raise(2, 150, 0), Num::ZERO);
}

#[test]
fn thresholds_are_positive_and_strictly_ascending_as_built_and_as_read() {
    let thresholds = |levels: &[i64]| Thresholds::new(levels.iter().map(|&value| Num::int(value)));
    for refused in [
        &[][..],
        &[0],
        &[-5, 100],
        &[100, 100],
        &[300, 100],
        &[100, 300, 200],
    ] {
        assert_eq!(thresholds(refused), None, "{refused:?}");
    }
    assert_eq!(thresholds(&[1]).unwrap().get(), [Num::int(1)]);
    assert_eq!(
        thresholds(&[100, 101, 300]).unwrap().get(),
        [Num::int(100), Num::int(101), Num::int(300)]
    );
    let read = |text: &str| Toml::parse::<TrackData>(text);
    let refusal = |text: &str| read(text).unwrap_err().message().to_owned();
    assert_eq!(
        read("levels = [\"0.5\", 300]\nlevel = true").unwrap(),
        TrackData::new(Thresholds::new([Num::HALF, Num::int(300)]).unwrap(), true)
    );
    assert_eq!(
        read("levels = [100, 300]\nmodifiers = [\"veteran\", \"elite\"]\npoints = [0, 0, 3]")
            .unwrap(),
        TrackData {
            modifiers: ["veteran", "elite"]
                .map(|name| DeclaredName::new(name).unwrap())
                .to_vec(),
            points: Some(vec![0, 0, 3]),
            ..TrackData::new(Thresholds::new([100, 300].map(Num::int)).unwrap(), false)
        }
    );
    for refused in ["levels = []", "levels = [0]", "levels = [300, 100]"] {
        assert!(
            refusal(refused).starts_with("a track has a level 2"),
            "{refused}"
        );
    }
    // An integer past what a number holds fails before the order is checked.
    assert!(
        refusal("levels = [9223372036854775807]")
            .starts_with("9223372036854775807 is past what a number holds")
    );
}
