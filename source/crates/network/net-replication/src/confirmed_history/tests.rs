use super::*;

#[derive(Clone, PartialEq, Debug)]
struct TestValue(f32);

/// An entry as the history resolves it: explicit, or an anchor and the tick of the explicit
/// entry it takes its state from.
#[derive(Debug, PartialEq)]
enum Entry {
    Explicit(HistoryState<TestValue>),
    Same(NetTick),
}

fn explicit(value: f32) -> Entry {
    Entry::Explicit(HistoryState::Updated(TestValue(value)))
}

fn removed() -> Entry {
    Entry::Explicit(HistoryState::Removed)
}

/// An anchor unchanged from the explicit entry at `source`.
fn same(source: u32) -> Entry {
    Entry::Same(NetTick::new(source))
}

fn entries(history: &ConfirmedHistory<TestValue>) -> Vec<(NetTick, Entry)> {
    history
        .entries
        .iter()
        .map(|entry| {
            let tick = entry.tick;
            let resolved = if let Some(index) = history.explicit.index_at(tick) {
                Entry::Explicit(history.explicit.get(index).unwrap().value.state.clone())
            } else {
                let source = history.explicit.index_before(tick).unwrap();
                Entry::Same(history.explicit.tick(source).unwrap())
            };
            (tick, resolved)
        })
        .collect()
}

fn effective_value_at(history: &ConfirmedHistory<TestValue>, tick: NetTick) -> Option<f32> {
    history
        .get_state_at_or_before(tick)
        .and_then(HistoryState::value)
        .map(|value| value.0)
}

#[test]
fn an_insert_takes_exact_samples_out_of_order() {
    let mut history = ConfirmedHistory::<TestValue>::default();
    history.insert_present(NetTick::new(5), RepliconTick::new(5), TestValue(5.0));
    history.insert_present(NetTick::new(1), RepliconTick::new(1), TestValue(1.0));
    history.insert_removed(NetTick::new(3), RepliconTick::new(3));

    assert_eq!(
        entries(&history),
        vec![
            (NetTick::new(1), explicit(1.0)),
            (NetTick::new(3), removed()),
            (NetTick::new(5), explicit(5.0)),
        ]
    );
    assert_eq!(effective_value_at(&history, NetTick::new(2)), Some(1.0));
    assert!(
        history
            .get_state_at_or_before(NetTick::new(3))
            .and_then(HistoryState::value)
            .is_none()
    );
    assert_eq!(effective_value_at(&history, NetTick::new(5)), Some(5.0));

    // A at 0, then A again at 2, then a late B at 1: the second A was sent, so it stays the
    // value at 2, where an anchor at 2 would take the late B.
    let mut history = ConfirmedHistory::<TestValue>::default();
    history.insert_present(NetTick::new(0), RepliconTick::new(0), TestValue(1.0));
    history.insert_present(NetTick::new(2), RepliconTick::new(2), TestValue(1.0));
    history.insert_present(NetTick::new(1), RepliconTick::new(1), TestValue(2.0));
    assert_eq!(
        entries(&history),
        vec![
            (NetTick::new(0), explicit(1.0)),
            (NetTick::new(1), explicit(2.0)),
            (NetTick::new(2), explicit(1.0)),
        ]
    );
    assert_eq!(effective_value_at(&history, NetTick::new(1)), Some(2.0));
    assert_eq!(effective_value_at(&history, NetTick::new(2)), Some(1.0));

    // Messages 7, 8 and 9 all at tick 4, as a paused server sends them: each in turn is the
    // value of the newest message held, whatever the order they arrive in.
    let tick = NetTick::new(4);
    for (arrivals, newest) in [
        ([(8, 2.0), (7, 1.0), (9, 3.0)], [2.0, 2.0, 3.0]),
        ([(9, 3.0), (8, 2.0), (7, 1.0)], [3.0, 3.0, 3.0]),
        ([(7, 1.0), (8, 2.0), (8, 4.0)], [1.0, 2.0, 4.0]),
    ] {
        let mut history = ConfirmedHistory::<TestValue>::default();
        for ((message, value), newest) in arrivals.into_iter().zip(newest) {
            history.insert_present(tick, RepliconTick::new(message), TestValue(value));
            assert_eq!(
                entries(&history),
                vec![(tick, explicit(newest))],
                "{arrivals:?}"
            );
        }
    }
}

/// Strict-before lookup excludes the entry at the requested tick.
#[test]
fn get_state_before_excludes_the_requested_tick() {
    let mut history = ConfirmedHistory::<TestValue>::default();
    history.insert_present(NetTick::new(1), RepliconTick::new(1), TestValue(1.0));
    history.insert_removed(NetTick::new(3), RepliconTick::new(3));
    history.insert_present(NetTick::new(5), RepliconTick::new(5), TestValue(5.0));

    assert!(history.get_state_before(NetTick::new(1)).is_none());
    assert_eq!(
        history
            .get_state_before(NetTick::new(3))
            .and_then(HistoryState::value),
        Some(&TestValue(1.0))
    );
    assert!(matches!(
        history.get_state_before(NetTick::new(5)),
        Some(HistoryState::Removed)
    ));
}

#[test]
fn an_unchanged_mark_keeps_the_later_samples() {
    let mut history = ConfirmedHistory::<TestValue>::default();
    history.insert_present(NetTick::new(2), RepliconTick::new(2), TestValue(2.0));
    history.insert_present(NetTick::new(10), RepliconTick::new(10), TestValue(10.0));

    assert!(history.add_unchanged(NetTick::new(5)));
    assert_eq!(
        entries(&history),
        vec![
            (NetTick::new(2), explicit(2.0)),
            (NetTick::new(5), same(2)),
            (NetTick::new(10), explicit(10.0)),
        ]
    );
    assert_eq!(effective_value_at(&history, NetTick::new(5)), Some(2.0));
    assert_eq!(effective_value_at(&history, NetTick::new(9)), Some(2.0));
    assert_eq!(effective_value_at(&history, NetTick::new(10)), Some(10.0));
}

#[test]
fn an_unchanged_mark_follows_a_late_insert_before_it() {
    let mut history = ConfirmedHistory::<TestValue>::default();
    history.insert_present(NetTick::new(1), RepliconTick::new(1), TestValue(1.0));
    history.insert_present(NetTick::new(3), RepliconTick::new(3), TestValue(2.0));
    assert!(history.add_unchanged(NetTick::new(7)));

    history.insert_present(NetTick::new(5), RepliconTick::new(5), TestValue(3.0));

    assert_eq!(
        entries(&history),
        vec![
            (NetTick::new(1), explicit(1.0)),
            (NetTick::new(3), explicit(2.0)),
            (NetTick::new(5), explicit(3.0)),
            (NetTick::new(7), same(5)),
        ]
    );
    assert_eq!(
        effective_value_at(&history, NetTick::new(7)),
        Some(3.0),
        "the unchanged tick should resolve to the late C@5 update"
    );
}

#[test]
fn an_equal_value_after_an_unchanged_mark_is_stored_as_sent() {
    let mut history = ConfirmedHistory::<TestValue>::default();
    history.insert_present(NetTick::new(1), RepliconTick::new(1), TestValue(1.0));
    history.insert_present(NetTick::new(3), RepliconTick::new(3), TestValue(2.0));
    assert!(history.add_unchanged(NetTick::new(7)));

    history.insert_present(NetTick::new(9), RepliconTick::new(9), TestValue(2.0));

    assert_eq!(
        entries(&history),
        vec![
            (NetTick::new(1), explicit(1.0)),
            (NetTick::new(3), explicit(2.0)),
            (NetTick::new(7), same(3)),
            (NetTick::new(9), explicit(2.0)),
        ]
    );
    assert_eq!(effective_value_at(&history, NetTick::new(9)), Some(2.0));
}

#[test]
fn a_different_value_after_an_unchanged_mark_is_stored_as_it_is() {
    let mut history = ConfirmedHistory::<TestValue>::default();
    history.insert_present(NetTick::new(1), RepliconTick::new(1), TestValue(1.0));
    history.insert_present(NetTick::new(3), RepliconTick::new(3), TestValue(2.0));
    assert!(history.add_unchanged(NetTick::new(7)));

    history.insert_present(NetTick::new(9), RepliconTick::new(9), TestValue(3.0));

    assert_eq!(
        entries(&history),
        vec![
            (NetTick::new(1), explicit(1.0)),
            (NetTick::new(3), explicit(2.0)),
            (NetTick::new(7), same(3)),
            (NetTick::new(9), explicit(3.0)),
        ]
    );
    assert_eq!(effective_value_at(&history, NetTick::new(7)), Some(2.0));
    assert_eq!(effective_value_at(&history, NetTick::new(9)), Some(3.0));
}

#[test]
fn an_equal_value_out_of_order_is_stored_as_sent() {
    // 1.0 at 1, 2.0 at 3 and an anchor at 7; a late 1.0 at 2, equal to the state before it, is
    // its own entry, so the anchor at 7 still takes 3's 2.0.
    let mut history = ConfirmedHistory::<TestValue>::default();
    history.insert_present(NetTick::new(1), RepliconTick::new(1), TestValue(1.0));
    history.insert_present(NetTick::new(3), RepliconTick::new(3), TestValue(2.0));
    assert!(history.add_unchanged(NetTick::new(7)));

    history.insert_present(NetTick::new(2), RepliconTick::new(2), TestValue(1.0));

    assert_eq!(
        entries(&history),
        vec![
            (NetTick::new(1), explicit(1.0)),
            (NetTick::new(2), explicit(1.0)),
            (NetTick::new(3), explicit(2.0)),
            (NetTick::new(7), same(3)),
        ]
    );
    assert_eq!(effective_value_at(&history, NetTick::new(2)), Some(1.0));
    assert_eq!(effective_value_at(&history, NetTick::new(7)), Some(2.0));
}

#[test]
fn a_pushed_unchanged_mark_is_the_newest_anchor() {
    let mut history = ConfirmedHistory::<TestValue>::default();
    history.insert_present(NetTick::new(2), RepliconTick::new(2), TestValue(2.0));

    assert_eq!(
        history.push_unchanged(NetTick::new(5)),
        Some(NetTick::new(2))
    );
    assert_eq!(
        history.push_unchanged(NetTick::new(8)),
        Some(NetTick::new(5))
    );
    assert_eq!(
        entries(&history),
        vec![
            (NetTick::new(2), explicit(2.0)),
            (NetTick::new(5), same(2)),
            (NetTick::new(8), same(2)),
        ]
    );
    assert_eq!(effective_value_at(&history, NetTick::new(8)), Some(2.0));
}

#[test]
fn an_insert_out_of_order_before_an_unchanged_anchor_keeps_its_value() {
    let mut history = ConfirmedHistory::<TestValue>::default();
    history.insert_present(NetTick::new(2), RepliconTick::new(2), TestValue(2.0));

    assert_eq!(
        history.push_unchanged(NetTick::new(5)),
        Some(NetTick::new(2))
    );

    history.insert_present(NetTick::new(1), RepliconTick::new(1), TestValue(1.0));
    assert_eq!(
        entries(&history),
        vec![
            (NetTick::new(1), explicit(1.0)),
            (NetTick::new(2), explicit(2.0)),
            (NetTick::new(5), same(2)),
        ]
    );
    assert_eq!(effective_value_at(&history, NetTick::new(5)), Some(2.0));

    assert_eq!(
        history.push_unchanged(NetTick::new(8)),
        Some(NetTick::new(5))
    );
    assert_eq!(
        entries(&history),
        vec![
            (NetTick::new(1), explicit(1.0)),
            (NetTick::new(2), explicit(2.0)),
            (NetTick::new(5), same(2)),
            (NetTick::new(8), same(2)),
        ]
    );
    assert_eq!(effective_value_at(&history, NetTick::new(8)), Some(2.0));
}

#[test]
fn an_insert_out_of_order_before_an_unchanged_tick_changes_its_value() {
    let mut history = ConfirmedHistory::<TestValue>::default();
    history.insert_present(NetTick::new(2), RepliconTick::new(2), TestValue(2.0));

    assert_eq!(
        history.push_unchanged(NetTick::new(5)),
        Some(NetTick::new(2))
    );

    history.insert_present(NetTick::new(3), RepliconTick::new(3), TestValue(3.0));
    assert_eq!(
        entries(&history),
        vec![
            (NetTick::new(2), explicit(2.0)),
            (NetTick::new(3), explicit(3.0)),
            (NetTick::new(5), same(3)),
        ]
    );
    assert_eq!(effective_value_at(&history, NetTick::new(5)), Some(3.0));

    assert_eq!(
        history.push_unchanged(NetTick::new(8)),
        Some(NetTick::new(5))
    );
    assert_eq!(
        entries(&history),
        vec![
            (NetTick::new(2), explicit(2.0)),
            (NetTick::new(3), explicit(3.0)),
            (NetTick::new(5), same(3)),
            (NetTick::new(8), same(3)),
        ]
    );
    assert_eq!(effective_value_at(&history, NetTick::new(8)), Some(3.0));
}

#[test]
fn an_insert_at_an_unchanged_tick_replaces_the_mark() {
    let mut history = ConfirmedHistory::<TestValue>::default();
    history.insert_present(NetTick::new(2), RepliconTick::new(2), TestValue(2.0));

    assert_eq!(
        history.push_unchanged(NetTick::new(5)),
        Some(NetTick::new(2))
    );

    history.insert_present(NetTick::new(5), RepliconTick::new(5), TestValue(5.0));
    assert_eq!(
        entries(&history),
        vec![
            (NetTick::new(2), explicit(2.0)),
            (NetTick::new(5), explicit(5.0)),
        ]
    );

    assert_eq!(
        history.push_unchanged(NetTick::new(8)),
        Some(NetTick::new(5))
    );
    assert_eq!(
        entries(&history),
        vec![
            (NetTick::new(2), explicit(2.0)),
            (NetTick::new(5), explicit(5.0)),
            (NetTick::new(8), same(5)),
        ]
    );
    assert_eq!(effective_value_at(&history, NetTick::new(8)), Some(5.0));
}

#[test]
fn a_clear_until_a_tick_writes_the_value_of_an_unchanged_front() {
    let mut history = ConfirmedHistory::<TestValue>::default();
    history.insert_present(NetTick::new(1), RepliconTick::new(1), TestValue(1.0));
    assert!(history.add_unchanged(NetTick::new(3)));
    assert!(history.add_unchanged(NetTick::new(7)));

    history.clear_until_tick(NetTick::new(3));

    assert_eq!(
        entries(&history),
        // The front at 3 takes the state of 1, which 7 then resolves to.
        vec![(NetTick::new(3), explicit(1.0)), (NetTick::new(7), same(3))]
    );
    assert_eq!(effective_value_at(&history, NetTick::new(7)), Some(1.0));
}

#[test]
fn clear_until_tick_keeps_effective_state_when_all_entries_are_older() {
    let mut history = ConfirmedHistory::<TestValue>::default();
    history.insert_present(NetTick::new(1), RepliconTick::new(1), TestValue(1.0));
    history.insert_present(NetTick::new(4), RepliconTick::new(4), TestValue(4.0));

    history.clear_until_tick(NetTick::new(6));

    assert_eq!(entries(&history), vec![(NetTick::new(6), explicit(4.0))]);
    assert_eq!(effective_value_at(&history, NetTick::new(6)), Some(4.0));
    assert_eq!(effective_value_at(&history, NetTick::new(9)), Some(4.0));
}

/// A late value at 4 inside the run from 1 moves the source of 7 and 9, after it, to 4, and
/// leaves 3, before it, on 1; a later prune to 8 keeps 9 resolving to 4's value through the
/// front.
#[test]
fn a_late_value_moves_the_run_after_it() {
    let mut history = ConfirmedHistory::<TestValue>::default();
    history.insert_present(NetTick::new(1), RepliconTick::new(1), TestValue(1.0));
    for tick in [3, 7, 9] {
        assert!(history.add_unchanged(NetTick::new(tick)));
    }
    history.insert_present(NetTick::new(4), RepliconTick::new(4), TestValue(4.0));
    assert_eq!(
        entries(&history),
        vec![
            (NetTick::new(1), explicit(1.0)),
            (NetTick::new(3), same(1)),
            (NetTick::new(4), explicit(4.0)),
            (NetTick::new(7), same(4)),
            (NetTick::new(9), same(4)),
        ]
    );
    assert_eq!(effective_value_at(&history, NetTick::new(3)), Some(1.0));
    assert_eq!(effective_value_at(&history, NetTick::new(9)), Some(4.0));

    history.clear_until_tick(NetTick::new(8));
    assert_eq!(effective_value_at(&history, NetTick::new(8)), Some(4.0));
    assert_eq!(effective_value_at(&history, NetTick::new(9)), Some(4.0));
}

/// With a value at 1, a removal at 4, a value at 6 and an unchanged anchor at 8, a range holds
/// the removal only when it covers tick 4: its start is exclusive and its end inclusive, and the
/// anchor at 8 resolves to the value at 6.
#[test]
fn has_removal_between_finds_the_removals_in_its_range() {
    let mut history = ConfirmedHistory::<TestValue>::default();
    history.insert_present(NetTick::new(1), RepliconTick::new(1), TestValue(1.0));
    history.insert_removed(NetTick::new(4), RepliconTick::new(4));
    history.insert_present(NetTick::new(6), RepliconTick::new(6), TestValue(6.0));
    assert!(history.add_unchanged(NetTick::new(8)));

    let ranges = [(0, 10), (3, 4), (4, 10), (1, 3), (5, 8), (8, 20)];
    assert_eq!(
        ranges.map(|(after, through)| history
            .has_removal_between(NetTick::new(after), NetTick::new(through))),
        [true, true, false, false, false, false]
    );
}
