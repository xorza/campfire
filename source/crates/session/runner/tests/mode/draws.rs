use std::num::{NonZeroU64, NonZeroUsize};

use campfire_math::{Rng, RngStream};
use campfire_sim::SimRng;

use super::*;

/// The mode's sequence of the tick `game` just ran, as a call draws from it.
fn mode_sequence(game: &Match) -> Rng {
    let opener = game.resource::<SimRng>().opener();
    opener.open(RngStream::new("script.mode"), StableId::MATCH)
}

#[test]
fn the_modes_draws_follow_on_through_its_calls_in_a_tick_and_start_again_in_the_next() {
    let drawer = r#"
fn take_input(ctx, player, name, value) {
    if value == "draw" {
        ctx.state.kind += `${ctx.pick([10, 20, 30])} ${ctx.chance(num(1) / 2)};`;
    } else if value == "below" {
        ctx.chance(-1);
    } else if value == "above" {
        ctx.chance(num(3) / 2);
    } else if value == "edges" {
        ctx.state.kind = `${ctx.chance(0)} ${ctx.chance(1)}`;
    } else if value == "empty" {
        ctx.pick([]);
    } else if value == "ints" {
        ctx.state.kind = `${ctx.random_int(-2, 7)} ${ctx.random_int(5, 5)}`;
    } else if value == "backwards" {
        ctx.random_int(3, 2);
    } else if value == "widest" {
        ctx.random_int(-9223372036854775807 - 1, 9223372036854775807);
    }
}
"#;
    let mut game = picking_match(drawer, ScriptLimits::ROOMY);
    let entries = [10, 20, 30];
    let count = NonZeroUsize::new(entries.len()).unwrap();
    let draw = |rng: &mut Rng| format!("{} {};", entries[rng.pick(count)], rng.chance(Num::HALF));
    // Two calls in one tick draw on from one sequence; the next tick's call from a new one.
    Mode::tick_inputs(
        &mut game,
        &[(0, input("probe", "draw")), (1, input("probe", "draw"))],
    );
    let mut rng = mode_sequence(&game);
    let first = format!("{}{}", draw(&mut rng), draw(&mut rng));
    assert_eq!(
        Mode::field(&game, "kind"),
        StateValue::Text(first.as_str().into())
    );
    Mode::tick_inputs(&mut game, &[(0, input("probe", "draw"))]);
    let second = draw(&mut mode_sequence(&game));
    assert_eq!(
        Mode::field(&game, "kind"),
        StateValue::Text(format!("{first}{second}"))
    );
    assert_eq!(Mode::failures(&mut game), []);
    // A chance of 0 never comes true, and one of 1 always does.
    Mode::tick_inputs(&mut game, &[(0, input("probe", "edges"))]);
    assert_eq!(
        Mode::field(&game, "kind"),
        StateValue::Text("false true".into())
    );
    // A whole number from -2 to 7 is -2 and one of the 10 below 10 drawn; one from 5 to 5 is 5,
    // drawn too, as a draw always takes its word.
    Mode::tick_inputs(&mut game, &[(0, input("probe", "ints"))]);
    let mut rng = mode_sequence(&game);
    let ten = NonZeroU64::new(10).unwrap();
    let ints = format!("{} {}", rng.below(ten).cast_signed() - 2, 5);
    assert_eq!(Mode::field(&game, "kind"), StateValue::Text(ints));
    // A probability outside 0 to 1, a pick from nothing, a draw whose `min` passes its `max` and
    // one of every `i64`, whose span of 2⁶⁴ no `u64` counts, fail the call.
    let refused = [
        ("below", ApiError::NotAProbability),
        ("above", ApiError::NotAProbability),
        ("empty", ApiError::EmptyPick),
        ("backwards", ApiError::NotARange),
        ("widest", ApiError::NotARange),
    ];
    for (value, error) in refused {
        Mode::tick_inputs(&mut game, &[(0, input("probe", value))]);
        assert_eq!(
            Mode::failures(&mut game),
            [FailureKind::Api(error)],
            "{value}"
        );
    }
}
