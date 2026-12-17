use campfire_common::StableNumber;

use super::*;

/// A bar of `buttons` buttons over the actions 0 to `actions` − 1, showing nothing.
fn bar(buttons: usize, actions: u32) -> PowerShortcuts {
    let cell = ShortcutCell {
        button: Entity::PLACEHOLDER,
        frame: Entity::PLACEHOLDER,
        icon: Entity::PLACEHOLDER,
        face: None,
        clock: None,
    };
    let actions: Vec<ActionId> = (0..actions).map(ActionId::new).collect();
    PowerShortcuts {
        root: Entity::PLACEHOLDER,
        buttons: vec![cell; buttons],
        picks: vec![None; actions.len()],
        shown: vec![None; buttons],
        actions,
    }
}

/// The unit `unit`'s pick, ready at `ready`, none for now.
fn pick(unit: u64, ready: Option<u64>) -> ShortcutPick {
    ShortcutPick {
        unit: StableId::from(StableNumber::new(unit)),
        slot: 0,
        takes: CastTakes::Point,
        ready: ready.map(Tick::new),
        percent: 0,
    }
}

#[test]
fn an_action_takes_the_unit_that_fires_it_soonest_the_first_of_those_ready_now() {
    let mut bar = bar(1, 1);
    // Ready at 300, then at 200, which fires sooner; at 250 does not.
    bar.offer(0, pick(1, Some(300)));
    bar.offer(0, pick(2, Some(200)));
    bar.offer(0, pick(3, Some(250)));
    assert_eq!(bar.picks[0], Some(pick(2, Some(200))));
    // Ready now beats any tick, and the first ready now keeps it.
    bar.offer(0, pick(4, None));
    bar.offer(0, pick(5, None));
    bar.offer(0, pick(6, Some(1)));
    assert_eq!(bar.picks[0], Some(pick(4, None)));
}

#[test]
fn the_bar_fills_its_buttons_from_the_first_with_the_actions_a_unit_fires_in_their_order() {
    // Of 4 actions, the units fire the second and the fourth: the first button shows the second,
    // the next the fourth, the last none.
    let mut bar = bar(3, 4);
    bar.offer(3, pick(1, None));
    bar.offer(1, pick(2, Some(5)));
    bar.fill();
    let second = ShortcutShown {
        action: ActionId::new(1),
        pick: pick(2, Some(5)),
    };
    let fourth = ShortcutShown {
        action: ActionId::new(3),
        pick: pick(1, None),
    };
    assert_eq!(bar.shown, [Some(second), Some(fourth), None]);
    // Of 1 button, the fourth shows nowhere; of none fired, every button shows none.
    let mut narrow = self::bar(1, 4);
    narrow.picks.clone_from(&bar.picks);
    narrow.fill();
    assert_eq!(narrow.shown, [Some(second)]);
    bar.picks.fill(None);
    bar.fill();
    assert_eq!(bar.shown, [None; 3]);
}
