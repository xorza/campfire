use campfire_client_files::{Chord, Key, KeyModifiers, KeysFile};
use campfire_common::{PlayerSlot, Tick, Ticks};
use campfire_sim::IdAllocator;

use super::*;
use crate::test_app;

/// A walker of the player's at `x` on the ground's x axis.
const fn walker(x: f32) -> Member {
    Member {
        rides: false,
        walks: true,
        at: Vec2::new(x, 0.0),
    }
}

/// The press of `key` of `group`, a select or an add `doubled`.
const fn pressed(key: GroupKey, group: usize, doubled: bool) -> GroupPress {
    GroupPress {
        key,
        group,
        doubled,
    }
}

/// The units of `group` of `groups`.
fn units_of(groups: &ControlGroups, group: usize) -> Vec<StableId> {
    ControlGroups::in_group(&groups.units, group).collect()
}

/// The group key of each choice.
const SELECT: GroupKey = GroupKey::Choose(Choice::Select);
const ADD: GroupKey = GroupKey::Choose(Choice::Add);

#[test]
fn a_make_takes_its_units_out_of_any_other_group_and_an_empty_one_empties_it() {
    let mut ids = IdAllocator::default();
    let [three, five] = [ids.allocate(), ids.allocate()];
    let mut groups = ControlGroups::default();
    let mut selection = Selection::default();
    let press = |groups: &mut ControlGroups, key, group, selection: &mut Selection| {
        groups.press(pressed(key, group, false), selection, |_| Some(walker(0.0)))
    };
    // Units 3 and 5 into group 1, then 5 into group 2: group 1 holds 3 alone.
    selection.pick(&[three, five], |_| None);
    assert_eq!(
        press(&mut groups, GroupKey::Make, 1, &mut selection),
        GroupAnswer::default()
    );
    assert_eq!(units_of(&groups, 1), [three, five]);
    selection.pick(&[five], |_| None);
    press(&mut groups, GroupKey::Make, 2, &mut selection);
    assert_eq!(units_of(&groups, 1), [three]);
    assert_eq!(units_of(&groups, 2), [five]);
    // A make leaves the selection, and one with nothing selected empties its group alone.
    assert_eq!(selection.get(), [five]);
    let mut none = Selection::default();
    press(&mut groups, GroupKey::Make, 1, &mut none);
    assert_eq!(units_of(&groups, 1).len(), 0);
    assert_eq!(units_of(&groups, 2), [five]);
}

#[test]
fn a_select_replaces_and_a_second_soon_after_looks_at_the_newest_unit() {
    let mut ids = IdAllocator::default();
    let [tank, ranger, other] = [ids.allocate(), ids.allocate(), ids.allocate()];
    let member = |unit| Some(walker(if unit == ranger { 20.0 } else { 10.0 }));
    let mut groups = ControlGroups::default();
    let mut selection = Selection::default();
    selection.pick(&[tank, ranger], |_| None);
    groups.press(pressed(GroupKey::Make, 0, false), &mut selection, member);
    selection.pick(&[other], |_| None);
    // A select replaces the selection, with the select voice, and leaves the camera.
    let first = groups.press(pressed(SELECT, 0, false), &mut selection, member);
    let selected = GroupAnswer {
        changed: true,
        voice: true,
        look_at: None,
    };
    assert_eq!(first, selected);
    assert_eq!(selection.get(), [tank, ranger]);
    // A second, doubled, looks at the newest unit, the ranger of the greatest id, at x 20, and
    // selects nothing new, all of it selected.
    let doubled = groups.press(pressed(SELECT, 0, true), &mut selection, member);
    let looks = GroupAnswer {
        look_at: Some(Vec2::new(20.0, 0.0)),
        ..GroupAnswer::default()
    };
    assert_eq!(doubled, looks);
    // Doubled with one of it not selected, it selects again too.
    selection.pick(&[tank], |_| None);
    let again = groups.press(pressed(SELECT, 0, true), &mut selection, member);
    assert_eq!(
        again,
        GroupAnswer {
            look_at: Some(Vec2::new(20.0, 0.0)),
            ..selected
        }
    );
    assert_eq!(selection.get(), [tank, ranger]);
    // A view looks at it and leaves the selection; an empty group's selects and looks at nothing.
    selection.pick(&[other], |_| None);
    let viewed = groups.press(pressed(GroupKey::View, 0, false), &mut selection, member);
    assert_eq!(viewed, looks);
    assert_eq!(selection.get(), [other]);
    for key in [SELECT, ADD, GroupKey::View] {
        let empty = groups.press(pressed(key, 1, true), &mut selection, member);
        assert_eq!(empty, GroupAnswer::default());
    }
    assert_eq!(selection.get(), [other]);
}

#[test]
fn an_add_drops_a_selection_or_a_group_of_a_unit_that_does_not_walk() {
    let mut ids = IdAllocator::default();
    let [building, bunker, tank, ranger] = [(); 4].map(|()| ids.allocate());
    let still = Member {
        walks: false,
        ..walker(0.0)
    };
    let member = |unit| {
        Some(match unit {
            _ if [building, bunker].contains(&unit) => still,
            _ if unit == tank => walker(7.0),
            _ => walker(0.0),
        })
    };
    let mut groups = ControlGroups::default();
    let mut selection = Selection::default();
    let make = |groups: &mut ControlGroups, group, units: &[StableId]| {
        let mut made = Selection::default();
        made.pick(units, |_| None);
        groups.press(pressed(GroupKey::Make, group, false), &mut made, member);
    };
    make(&mut groups, 0, &[tank]);
    make(&mut groups, 1, &[bunker, ranger]);
    let mut add = |group, selection: &mut Selection| {
        groups.press(pressed(ADD, group, false), selection, member)
    };
    let added = GroupAnswer {
        changed: true,
        ..GroupAnswer::default()
    };
    // An add of a walker's group to a selection of a building drops the building, with no
    // voice.
    selection.pick(&[building], |_| None);
    assert_eq!(add(0, &mut selection), added);
    assert_eq!(selection.get(), [tank]);
    // To a selection of walkers it adds; again, it changes nothing.
    selection.pick(&[ranger], |_| None);
    assert_eq!(add(0, &mut selection), added);
    assert_eq!(selection.get(), [tank, ranger]);
    assert_eq!(add(0, &mut selection), GroupAnswer::default());
    // A group whose first unit, of the least id, does not walk drops the walkers selected.
    assert_eq!(add(1, &mut selection), added);
    assert_eq!(selection.get(), [bunker, ranger]);
    // A second add soon after, all of the group selected, looks at its newest unit, the tank at
    // x 7, and adds nothing; with the tank not selected, it adds it too.
    let looks = GroupAnswer {
        look_at: Some(Vec2::new(7.0, 0.0)),
        ..GroupAnswer::default()
    };
    selection.pick(&[tank], |_| None);
    assert_eq!(
        groups.press(pressed(ADD, 0, true), &mut selection, member),
        looks
    );
    selection.pick(&[ranger], |_| None);
    assert_eq!(
        groups.press(pressed(ADD, 0, true), &mut selection, member),
        GroupAnswer {
            changed: true,
            ..looks
        }
    );
    assert_eq!(selection.get(), [tank, ranger]);
}

#[test]
fn a_unit_no_longer_the_player_s_leaves_its_group_and_a_rider_stays_unselected() {
    let mut ids = IdAllocator::default();
    let [sold, rider, tank] = [(); 3].map(|()| ids.allocate());
    let mut groups = ControlGroups::default();
    let mut selection = Selection::default();
    selection.pick(&[sold, rider, tank], |_| None);
    let all = |_| Some(walker(5.0));
    groups.press(pressed(GroupKey::Make, 0, false), &mut selection, all);
    // The first is sold, the second rides: a select takes the tank alone, and the sold unit
    // leaves the group, the rider staying in it.
    let member = |unit| {
        let rides = unit == rider;
        (unit != sold).then_some(Member {
            rides,
            ..walker(5.0)
        })
    };
    selection.pick(&[sold], |_| None);
    groups.press(pressed(SELECT, 0, false), &mut selection, member);
    assert_eq!(selection.get(), [tank]);
    assert_eq!(units_of(&groups, 0), [rider, tank]);
    // Out again, the rider is selected with it.
    groups.press(pressed(SELECT, 0, false), &mut selection, |_| {
        Some(walker(5.0))
    });
    assert_eq!(selection.get(), [rider, tank]);
}

#[test]
fn a_tap_doubles_the_same_group_s_within_the_double_click_time() {
    let rule = Press::default();
    let mut taps = GroupTaps::default();
    let mut tap = |group, at_ms| {
        let at = Duration::from_millis(at_ms);
        taps.tap(GroupTap { group, at }, rule)
    };
    // 0.5 s after doubles, and so does a third 0.5 s after that, as each notes its time; 0.501 s
    // after does not, nor another group's.
    assert!(!tap(1, 1000));
    assert!(tap(1, 1500));
    assert!(tap(1, 2000));
    assert!(!tap(1, 2501));
    assert!(!tap(2, 2600));
    assert!(!tap(1, 2700));
}

#[test]
fn the_rows_keys_make_select_and_look_at_the_player_s_groups() {
    let mut app = test_app::view();
    test_app::play(&mut app);
    let control = KeyModifiers {
        control: true,
        ..KeyModifiers::NONE
    };
    app.insert_resource(InputMap::new(KeysFile {
        items: Vec::new(),
        group_make: vec![Chord {
            key: Key::Digit1,
            modifiers: control,
        }],
        group_select: vec![Chord::plain(Key::Digit1)],
        ..KeysFile::default()
    }));
    app.init_resource::<ButtonInput<KeyCode>>();
    app.add_message::<SelectionVoice>();
    app.insert_resource(CameraRig::new(CameraRig::DEFAULT, Vec2::ZERO, None));
    app.add_plugins(ControlGroupsPlugin);
    // The client plays slot 1: two of its walkers, one at (30, 40), one sold, and another
    // player's.
    let mut ids = IdAllocator::default();
    let mut unit = |app: &mut App, player_slot, at: (i32, i32, i32)| {
        let parts = (
            ids.allocate(),
            Owner::new(PlayerSlot::new(player_slot)),
            Position::from(at),
            Destination::default(),
        );
        let entity = app.world_mut().spawn(parts).id();
        *app.world().get::<StableId>(entity).unwrap()
    };
    let tank = unit(&mut app, 1, (10, 0, 20));
    let ranger = unit(&mut app, 1, (30, 0, 40));
    let sold = unit(&mut app, 1, (50, 0, 60));
    let others = unit(&mut app, 0, (70, 0, 80));
    let sold_entity = app.world().resource::<EntityIndex>().get(sold).unwrap();
    app.world_mut()
        .entity_mut(sold_entity)
        .insert(Sold::new(Tick::new(1), Ticks::new(1)));
    let press = |app: &mut App, keys: &[KeyCode]| {
        let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        input.reset_all();
        input.release_all();
        for &key in keys {
            input.press(key);
        }
        app.update();
    };
    // Control with 1 makes the first group of the selection, the other player's unit no longer
    // in it as the group is read.
    app.world_mut()
        .resource_mut::<Selection>()
        .pick(&[tank, ranger, sold, others], |_| None);
    press(&mut app, &[KeyCode::ControlLeft, KeyCode::Digit1]);
    app.world_mut()
        .resource_mut::<Selection>()
        .pick(&[others], |_| None);
    // 1 selects the group, less the sold unit and the other player's, and the camera stays at
    // the origin; 1 again at once, the test's clock still, looks at the newest, the ranger.
    press(&mut app, &[KeyCode::Digit1]);
    assert_eq!(app.world().resource::<Selection>().get(), [tank, ranger]);
    assert_eq!(app.world().resource::<CameraRig>().pivot(), Vec2::ZERO);
    press(&mut app, &[KeyCode::Digit1]);
    assert_eq!(
        app.world().resource::<CameraRig>().pivot(),
        Vec2::new(30.0, 40.0)
    );
    assert_eq!(
        units_of(app.world().resource::<ControlGroups>(), 0),
        [tank, ranger]
    );
}
