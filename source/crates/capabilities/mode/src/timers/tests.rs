use campfire_script::CapabilityRefusal;

use super::*;
use crate::error::ModeRefusal;

/// The timer `name` a call of tick `now` sets, due `after` ticks on.
fn set(timers: &mut Timers, now: u64, name: TimerId, after: u64, every: Option<u64>) {
    let start = TimerStart {
        script: ListPlace::FIRST,
        name,
        after: Ticks::new(after),
        every: every.map(Ticks::new),
        data: None,
    };
    timers.set(Tick::new(now), start).unwrap();
}

/// The name and the due tick of each timer, the earliest first.
fn held(timers: &Timers) -> Vec<(TimerId, u64)> {
    (timers.timers.iter().rev())
        .map(|timer| (timer.name, timer.due.get()))
        .collect()
}

/// The timer `name` of `script`, due `after` ticks on.
fn start(script: usize, name: usize, after: usize) -> TimerStart {
    TimerStart {
        script: ListPlace::new(script).unwrap(),
        name: TimerId::at(name),
        after: Ticks::new(u64::try_from(after).unwrap()),
        every: None,
        data: None,
    }
}

#[test]
fn a_name_of_a_script_is_one_timer_set_again_from_its_last_call() {
    // A set at tick 0 due at 10, then again at tick 5 due at 20 (5 + 15): one timer, due 20.
    let [a, b] = [0, 1].map(TimerId::at);
    let mut timers = Timers::default();
    set(&mut timers, 0, a, 10, None);
    set(&mut timers, 5, a, 15, None);
    assert_eq!(held(&timers), [(a, 20)]);
    // Another name of the script, and the name of another script, are timers of their own.
    set(&mut timers, 5, b, 1, None);
    timers.set(Tick::new(5), start(1, 0, 1)).unwrap();
    assert_eq!(timers.count(), 3);
    assert_eq!(
        timers.names_of(ListPlace::FIRST).collect::<Vec<_>>(),
        [a, b]
    );
    assert!(timers.sound());

    // A cancel ends the one timer of its name, and of an unheld name nothing.
    timers.cancel(ListPlace::FIRST, a);
    timers.cancel(ListPlace::FIRST, a);
    assert_eq!(timers.count(), 2);
    assert_eq!(timers.names_of(ListPlace::FIRST).collect::<Vec<_>>(), [b]);

    // A call that sets the name of the timer it runs for leaves the new one, which its fire
    // ends not: A repeats every 3 from tick 3, and its call at 3 sets it once, due 3 + 4.
    let mut own = Timers::default();
    set(&mut own, 0, a, 3, Some(3));
    let firing = own.due(Tick::new(3)).unwrap().firing();
    set(&mut own, 3, a, 4, None);
    own.fire(firing);
    assert_eq!(held(&own), [(a, 7)]);
    assert!(own.sound());
}

#[test]
fn the_timers_stop_at_their_most_and_a_restore_at_one_past_or_a_repeated_name() {
    // `MOST` names of one script, each due before the last set, so each goes last: sound; a
    // held name sets again, a new one is refused.
    let mut timers = Timers::default();
    for name in 0..Timers::MOST {
        timers
            .set(Tick::ZERO, start(0, name, Timers::MOST + 1 - name))
            .unwrap();
    }
    assert_eq!(timers.count(), Timers::MOST);
    assert!(timers.sound());
    assert_eq!(timers.set(Tick::ZERO, start(0, 7, 1)), Ok(()));
    assert_eq!(timers.count(), Timers::MOST);
    let new = start(0, Timers::MOST, 1);
    assert_eq!(timers.set(Tick::ZERO, new.clone()), Err(TimersFull));
    assert_eq!(timers.count(), Timers::MOST);

    // One past, as a snapshot may hold it, is refused, and so is a name held twice.
    // The new name, due after the rest and set last, goes first.
    let mut past = timers.clone();
    let timer = Timer {
        script: new.script,
        name: new.name,
        due: Tick::new(u64::try_from(Timers::MOST + 2).unwrap()),
        seq: past.next_seq,
        every: None,
        data: None,
    };
    past.timers.insert(0, timer);
    past.next_seq += 1;
    assert!(!past.sound());
    let mut twice = Timers::default();
    for name in [0, 1] {
        twice.set(Tick::ZERO, start(0, name, 1)).unwrap();
    }
    assert!(twice.sound());
    twice.timers[1].name = twice.timers[0].name;
    assert!(!twice.sound());
    // The refusal's text names the bound.
    let text = ModeRefusal::TooManyTimers.message();
    assert!(
        text.ends_with(&format!(" {} timers", Timers::MOST)),
        "{text}"
    );
}

#[test]
fn a_timer_fires_by_its_own_number_whatever_its_call_did() {
    // A repeats every 3 ticks from tick 3, and B is due once at tick 30.
    let [a, b] = [0, 1].map(TimerId::at);
    let mut timers = Timers::default();
    set(&mut timers, 0, a, 3, Some(3));
    set(&mut timers, 0, b, 30, None);
    assert!(timers.due(Tick::new(2)).is_none());
    let firing = timers.due(Tick::new(3)).unwrap().firing();
    assert_eq!(timers.due(Tick::new(3)).unwrap().name, a);

    // With no cancel, its fire sets it again a period on.
    let mut fired = timers.clone();
    fired.fire(firing);
    assert_eq!(held(&fired), [(a, 6), (b, 30)]);

    // Its own call cancelled it: its fire ends no other timer.
    let mut cancelled = timers.clone();
    cancelled.cancel(ListPlace::FIRST, a);
    cancelled.fire(firing);
    assert_eq!(held(&cancelled), [(b, 30)]);
    assert!(cancelled.due(Tick::new(3)).is_none());
    assert_eq!(cancelled.due(Tick::new(30)).unwrap().name, b);

    // Its call cancelled it and set it again: the new timer is another, which stays.
    let mut set_again = timers.clone();
    set_again.cancel(ListPlace::FIRST, a);
    set(&mut set_again, 3, a, 3, Some(3));
    set_again.fire(firing);
    assert_eq!(held(&set_again), [(a, 6), (b, 30)]);

    // The only timer, cancelled by its call, leaves none, where a pop of the last had none
    // to take.
    let mut alone = Timers::default();
    set(&mut alone, 0, a, 3, Some(3));
    let firing = alone.due(Tick::new(3)).unwrap().firing();
    alone.cancel(ListPlace::FIRST, a);
    alone.fire(firing);
    assert_eq!(held(&alone), []);
}
