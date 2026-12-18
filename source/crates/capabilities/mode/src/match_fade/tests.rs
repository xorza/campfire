use campfire_values::internals::named_as_data;

use super::*;

fn fade(rise: u32, hold: u32, fall: u32) -> MatchFade {
    MatchFade {
        blend: FadeBlend::Add,
        from: Num::from_bits(Num::ONE.to_bits() * 3 / 5),
        to: Num::ZERO,
        rise,
        hold,
        fall,
        start: Tick::new(10),
    }
}

fn levels(fade: MatchFade) -> Vec<Option<Num>> {
    (9..18).map(|tick| fade.level(Tick::new(tick))).collect()
}

#[test]
fn a_fade_rises_holds_and_falls_a_step_a_tick_from_its_start() {
    // The rain's lightning: 0.6 to 0 over a rise of 1, a hold of 2 and a fall of 2, from tick
    // 10. Tick 9 is before it; 10 shows 0.6, its first step; 11 the rise's end, 0; 12 and 13
    // the hold, 0; 14 and 15 the fall's 1/3 and 2/3 back of the 0.6, 0.2 and 0.4; 16 is past
    // it.
    let six = Num::from_bits(Num::ONE.to_bits() * 3 / 5);
    let [_, two_tenths, four_tenths] = [0, 1, 2].map(|step| {
        six.checked_mul_div_int(step, 3, Rounding::NearestEven)
            .unwrap()
    });
    let z = Some(Num::ZERO);
    assert_eq!(
        levels(fade(1, 2, 2)),
        [
            None,
            Some(six),
            z,
            z,
            z,
            Some(two_tenths),
            Some(four_tenths),
            None,
            None
        ]
    );
    // A fade of no rise steps once as it begins, so its start shows its hold: of a hold of 2,
    // ticks 10 and 11, then its fall of 2, 0.2 and 0.4.
    assert_eq!(
        levels(fade(0, 2, 2)),
        [
            None,
            z,
            z,
            Some(two_tenths),
            Some(four_tenths),
            None,
            None,
            None,
            None
        ]
    );
    // Of no hold nor fall it shows its rise alone, and of none at all it ends as it begins.
    assert_eq!(levels(fade(1, 0, 0))[1..4], [Some(six), z, None]);
    assert_eq!(levels(fade(0, 0, 0))[1..3], [None, None]);
}

#[test]
fn a_rise_moves_by_its_share_of_the_way() {
    // From 0.6 to 0 over 3 ticks: 0.6, 0.4, 0.2, 0, each a third of 0.6 less.
    let fade = MatchFade {
        rise: 3,
        ..fade(3, 0, 0)
    };
    let six = fade.from;
    let thirds = [3, 2, 1, 0].map(|left| {
        Some(
            six.checked_mul_div_int(left, 3, Rounding::NearestEven)
                .unwrap(),
        )
    });
    assert_eq!(levels(fade)[1..5], thirds);
}

#[test]
fn each_fade_blend_is_named_in_scripts_as_data_names_it() {
    named_as_data::<FadeBlend>();
}
