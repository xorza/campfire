use std::collections::BTreeMap;

use campfire_client_files::{PlayerColors, TagMark};
use campfire_common::PlayerSlot;
use campfire_math::Num;

use super::*;

#[test]
fn a_tag_names_its_wearer_s_place_low_and_its_tint_s_high_each_from_one() {
    // Two teams' colors and no player's, then the one tint: team 3 is the second's place, 2,
    // and the tint is third, so 3 in the high half.
    let file = || ColorsFile::new(vec![[255, 0, 0], [0, 0, 255]], None).unwrap();
    let colors = MatchColors::new(ColorSources {
        file: file(),
        ..ColorSources::default()
    });
    let tag = |team: Option<u8>, tint| {
        colors
            .tag(Paint {
                wearer: team.map(|team| Wearer::Team(Team::new(team))),
                tint,
                opacity: Opacity::Full,
            })
            .value
    };
    assert_eq!(tag(None, None), 0);
    assert_eq!(tag(Some(0), None), 1);
    assert_eq!(tag(Some(3), None), 2);
    assert_eq!(tag(Some(3), Some(Tint::Blocked)), 2 | (3 << 16));
    assert_eq!(tag(None, Some(Tint::Blocked)), 3 << 16);
    // Half opacity is the top bit, beside the team's and the tint's places.
    let half = |team: Option<u8>, tint| {
        let opacity = Opacity::Half;
        let wearer = team.map(|team| Wearer::Team(Team::new(team)));
        colors
            .tag(Paint {
                wearer,
                tint,
                opacity,
            })
            .value
    };
    assert_eq!(half(None, None), 1 << 31);
    assert_eq!(
        half(Some(3), Some(Tint::Blocked)),
        2 | (3 << 16) | (1 << 31)
    );
    assert_eq!(Opacity::of(TagSet::default()), Opacity::Full);
    assert_eq!(
        Opacity::of(TagSet::from([Vision::HIDING.tag()])),
        Opacity::Half
    );
    // The buffer's colors, in linear light: sRGB's full red and blue are full, and the tint
    // red.
    assert_eq!(
        colors.linear(),
        [
            [1.0, 0.0, 0.0, 1.0],
            [0.0, 0.0, 1.0, 1.0],
            [1.0, 0.0, 0.0, 1.0]
        ]
    );
    // A mark's tint of −0.5 follows the build's, in 30 steps of its fade: team 3 and the
    // mark's first step, the third color past the two teams', 4, and its last, 33.
    let mark = TagMark {
        tag: DeclaredName::new("disabled").unwrap(),
        tint: MarkTint::Color([-Num::HALF; 3]),
        fade_ms: 1000,
        blink_ms: None,
        stills: true,
        icon: None,
    };
    let worn = TagMark {
        tint: MarkTint::Worn,
        ..mark.clone()
    };
    let colors = MatchColors::new(ColorSources {
        file: file(),
        tints: vec![mark.tint, worn.tint],
        ..ColorSources::default()
    });
    // A mark of the color worn follows, 30 steps of each team's: team 3's, the second's, first
    // step is the 30 + 30 + 1st past the build's tint and the two colors, 64. A model of no
    // wearer takes none.
    let worn_tag = |team: Option<u8>| {
        let paint = Paint {
            wearer: team.map(|team| Wearer::Team(Team::new(team))),
            tint: Some(Tint::Mark { mark: 1, step: 0 }),
            opacity: Opacity::Full,
        };
        colors.tag(paint).value
    };
    assert_eq!(worn_tag(Some(3)), 2 | (64 << 16));
    assert_eq!(worn_tag(None), 0);
    let tag = |step| {
        let tint = Some(Tint::Mark { mark: 0, step });
        let opacity = Opacity::Full;
        colors
            .tag(Paint {
                wearer: None,
                tint,
                opacity,
            })
            .value
    };
    assert_eq!(tag(0), 4 << 16);
    assert_eq!(tag(29), 33 << 16);
    let linear = colors.linear();
    assert_eq!(linear.len(), 2 + 1 + 30 + 2 * 30);
    assert_eq!(linear[63], [0.0, 0.0, 1.0 / 30.0, 1.0]);
    assert_eq!(linear[92], [0.0, 0.0, 1.0, 1.0]);
    let first = -0.5 * (1.0 / 30.0);
    assert_eq!(linear[3], [first, first, first, 1.0]);
    assert_eq!(linear[32], [-0.5, -0.5, -0.5, 1.0]);
}

#[test]
fn a_player_wears_the_color_it_holds_or_its_team_s() {
    let name = |text: &str| DeclaredName::new(text).unwrap();
    let own = PlayerColors {
        choice: name("color"),
        values: BTreeMap::from([(name("gold"), [255, 255, 0])]),
    };
    let file = ColorsFile::new(vec![[255, 0, 0], [0, 0, 255]], Some(own)).unwrap();
    let mut colors = MatchColors::new(ColorSources {
        file: file.clone(),
        player_slots: 3,
        ..ColorSources::default()
    });
    let player = |player_slot| Wearer::Player(PlayerSlot::new(player_slot));
    // Two teams, then three players, whose places follow the teams'; the tint is the sixth.
    assert_eq!([player(0), player(2)].map(|at| colors.place(at)), [2, 4]);
    let blocked = Paint {
        wearer: Some(player(2)),
        tint: Some(Tint::Blocked),
        opacity: Opacity::Full,
    };
    assert_eq!(colors.tag(blocked).value, 5 | (6 << 16));
    // Until they are known, the teams' in turn.
    assert_eq!(colors.rgb(player(2)), [255, 0, 0]);
    let (gold, rose) = (name("gold"), name("rose"));
    let held = |value| colors.color_of(Team::new(1), |_| value);
    assert_eq!(held(Some(&gold)), [255, 255, 0]);
    assert_eq!(held(None), [0, 0, 255]);
    // A value the file gives no color is its team's too.
    assert_eq!(held(Some(&rose)), [0, 0, 255]);
    colors.players[2] = [255, 255, 0];
    assert_eq!(colors.rgb(player(2)), [255, 255, 0]);
    assert_eq!(colors.linear()[4], [1.0, 1.0, 0.0, 1.0]);
    // A map that gives its two players' colors: they wear them from the start, and the third
    // its team's.
    let map = MapColors {
        players: vec![[1, 2, 3], [4, 5, 6]],
    };
    let mapped = MatchColors::new(ColorSources {
        file,
        map,
        player_slots: 3,
        tints: Vec::new(),
    });
    let worn = [0, 1, 2].map(|at| mapped.rgb(player(at)));
    assert_eq!(worn, [[1, 2, 3], [4, 5, 6], [255, 0, 0]]);
    assert_eq!(mapped.fixed, 2);
}
