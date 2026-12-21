use campfire_codec::Binary;
use campfire_common::Tick;
use campfire_script::CapabilityRefusal;
use campfire_values::NameId;

use super::*;

#[test]
fn a_restore_check_needs_the_timers_in_order_and_numbered_below_the_next() {
    // The test mode declares 7 timers, the first `a`, and lists one script. `a` and `b` set in
    // tick 0, due in ticks 2 and 1: kept by due time, then by number.
    let world = mode_match(SCRIPT, ScriptLimits::ROOMY);
    let t = TimerId::at(0);
    let mut timers = Timers::default();
    for (name, ticks) in [(0, 2), (1, 1)] {
        let start = TimerStart {
            script: ListPlace::FIRST,
            name: TimerId::at(name),
            after: Ticks::new(ticks),
            every: None,
            data: None,
        };
        timers.set(Tick::new(0), start).unwrap();
    }
    assert!(timers.check(&world));
    // A name held twice fails.
    let mut twice = timers.clone();
    twice.timers_mut()[0].name = TimerId::at(1);
    assert!(!twice.check(&world));
    // A timer of a name the mode does not declare fails, and one of a script past its list.
    let mut stranger = timers.clone();
    stranger.timers_mut()[0].name = TimerId::at(7);
    assert!(!stranger.check(&world));
    let mut unlisted = timers.clone();
    unlisted.timers_mut()[0].script = ListPlace::new(1).unwrap();
    assert!(!unlisted.check(&world));
    // Data of an enum's member, which no script's data is, fails.
    let mut member = timers.clone();
    member.timers_mut()[0].data = Some(StateValue::Member(0));
    assert!(!member.check(&world));
    let mut swapped = timers.clone();
    swapped.timers_mut().swap(0, 1);
    assert!(!swapped.check(&world));
    let mut behind = timers;
    *behind.next_seq_mut() = 1;
    assert!(!behind.check(&world));

    // A repeating timer of the longest period, due at the limit, with the count of timers at
    // the limit: it fires, and sets itself 2⁶² ticks on, within a `u64`. A period or a count
    // past the limit, or a period of no ticks, fails: a time to decode, the rest the check.
    let mut last = Timers::default();
    let start = TimerStart {
        script: ListPlace::FIRST,
        name: t,
        after: Ticks::LIMIT,
        every: Some(Ticks::LIMIT),
        data: None,
    };
    last.set(Tick::ZERO, start).unwrap();
    *last.next_seq_mut() = Tick::LIMIT.get();
    assert!(last.check(&world));
    let mut fired = last.clone();
    let firing = fired.due(Tick::new(u64::MAX)).unwrap().firing();
    fired.fire(firing);
    assert_eq!(fired.timers_mut()[0].due, Tick::new(1 << 63));
    let changed = |change: fn(&mut Timers)| {
        let mut timers = last.clone();
        change(&mut timers);
        Binary::decodes_again(&timers) && timers.check(&world)
    };
    assert!(!changed(|timers| *timers.next_seq_mut() += 1));
    assert!(!changed(
        |timers| timers.timers_mut()[0].due = Tick::new(Tick::LIMIT.get() + 1)
    ));
    assert!(!changed(
        |timers| timers.timers_mut()[0].every = Some(Ticks::new(Tick::LIMIT.get() + 1))
    ));
    assert!(!changed(
        |timers| timers.timers_mut()[0].every = Some(Ticks::ZERO)
    ));
}

#[test]
fn a_timer_of_a_new_name_past_the_most_fails_its_call_and_a_held_name_sets_again() {
    const SETS: &str = r#"
fn take_input(ctx, player, name, value) {
    if name == "phase" {
        ctx.cancel_timer("a");
        ctx.after("b", 1000);
    } else {
        ctx.after(value, 1000);
    }
}
"#;
    let mut game = picking_match(SETS, ScriptLimits::ROOMY);
    // All but one of the match's timers, of a script past the list, due long after the test, each
    // before the last set, so each goes last.
    let others = Timers::MOST - 1;
    let mut timers = game.resource_mut::<Timers>();
    assert_eq!(timers.count(), 0);
    for index in 0..others {
        let start = TimerStart {
            script: ListPlace::new(1).unwrap(),
            name: TimerId::at(index),
            after: Ticks::new(u64::try_from(1_000_000 - index).unwrap()),
            every: None,
            data: None,
        };
        timers.set(Tick::ZERO, start).unwrap();
    }
    let held = |game: &Match| {
        let timers = game.resource::<Timers>();
        (
            timers.count(),
            timers.names_of(ListPlace::FIRST).collect::<Vec<_>>(),
        )
    };
    let names = game.resource::<MatchNames>();
    let [a, b] = ["a", "b"].map(|name| names.named::<TimerId>(name).unwrap());
    // `a` is the last that fits; set again in the next tick it fits, as held, and `b` does not.
    Mode::tick_inputs(&mut game, &[(0, input("probe", "a"))]);
    assert_eq!(Mode::failures(&mut game), []);
    assert_eq!(held(&game), (Timers::MOST, vec![a]));
    Mode::tick_inputs(
        &mut game,
        &[(0, input("probe", "a")), (0, input("probe", "b"))],
    );
    assert_eq!(
        Mode::failures(&mut game),
        [FailureKind::Api(ModeRefusal::TooManyTimers.refused())]
    );
    assert_eq!(held(&game), (Timers::MOST, vec![a]));
    // A call that cancels `a` has room for `b`, and then `a` has none.
    Mode::tick_inputs(&mut game, &[(0, input("phase", ""))]);
    assert_eq!(Mode::failures(&mut game), []);
    assert_eq!(held(&game), (Timers::MOST, vec![b]));
    Mode::tick_inputs(&mut game, &[(0, input("probe", "a"))]);
    assert_eq!(
        Mode::failures(&mut game),
        [FailureKind::Api(ModeRefusal::TooManyTimers.refused())]
    );
}
