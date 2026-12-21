use std::fmt::Write as _;

use super::*;

/// The modifiers of `shift` and `control`.
const fn held(shift: bool, control: bool) -> KeyModifiers {
    KeyModifiers {
        shift,
        control,
        alt: false,
    }
}

/// A block of `event` that maps `key` with `modifiers`, pressed down in a match.
fn block(text: &mut String, event: &str, key: &str, modifiers: &str) {
    writeln!(
        text,
        "CommandMap {event}\n  Key = {key}\n  Transition = DOWN\n  Modifiers = {modifiers}\n  \
         UseableIn = GAME\nEnd"
    )
    .unwrap();
}

/// The map of the English install's selection and view events, and its stop.
fn english() -> CommandMapIni {
    let mut text = String::new();
    for team in GROUPS {
        let key = format!("KEY_{team}");
        block(&mut text, &format!("CREATE_TEAM{team}"), &key, "CTRL");
        block(&mut text, &format!("SELECT_TEAM{team}"), &key, "NONE");
        block(&mut text, &format!("ADD_TEAM{team}"), &key, "SHIFT");
        block(&mut text, &format!("VIEW_TEAM{team}"), &key, "ALT");
    }
    for view in VIEWS {
        let key = format!("KEY_F{view}");
        block(&mut text, &format!("SAVE_VIEW{view}"), &key, "CTRL");
        block(&mut text, &format!("VIEW_VIEW{view}"), &key, "NONE");
    }
    for (event, key, modifiers) in [
        ("SELECT_ALL", "KEY_Q", "NONE"),
        ("SELECT_ALL_AIRCRAFT", "KEY_W", "NONE"),
        ("SELECT_MATCHING_UNITS", "KEY_E", "NONE"),
        ("SELECT_NEXT_UNIT", "KEY_RIGHT", "CTRL"),
        ("SELECT_PREV_UNIT", "KEY_LEFT", "CTRL"),
        ("SELECT_NEXT_WORKER", "KEY_UP", "CTRL"),
        ("SELECT_PREV_WORKER", "KEY_DOWN", "CTRL"),
        ("SELECT_HERO", "KEY_H", "CTRL"),
        ("VIEW_COMMAND_CENTER", "KEY_H", "NONE"),
        ("VIEW_LAST_RADAR_EVENT", "KEY_SPACE", "NONE"),
        ("STOP", "KEY_S", "NONE"),
        ("SCATTER", "KEY_X", "CTRL"),
        ("CREATE_FORMATION", "KEY_F", "CTRL"),
        ("PLACE_BEACON", "KEY_B", "CTRL"),
        ("DELETE_BEACON", "KEY_DEL", "NONE"),
        ("CHAT_EVERYONE", "KEY_ENTER", "NONE"),
        ("CHAT_ALLIES", "KEY_BACKSPACE", "NONE"),
        ("DIPLOMACY", "KEY_TAB", "NONE"),
        ("BEGIN_FORCEATTACK", "KEY_NONE", "CTRL"),
        ("BEGIN_WAYPOINTS", "KEY_NONE", "ALT"),
    ] {
        block(&mut text, event, key, modifiers);
    }
    let mut map = CommandMapIni::default();
    map.read(text.as_bytes()).unwrap();
    map.generate();
    map
}

#[test]
fn the_keys_are_the_map_s_and_the_engine_s_take_shift_where_the_map_or_the_panel_takes_them() {
    let mouse = MouseIni {
        drag_tolerance: 4,
        drag_tolerance_ms: 167,
    };
    let control = held(false, true);
    let with = |key, modifiers| Chord { key, modifiers };
    // The English map, with a panel button on G.
    let keys = keys_file(&mouse, &english(), &[Key::KeyG]).unwrap();
    assert_eq!(
        keys.press,
        Press {
            drag_px: 4.0,
            click_s: 0.167,
            double_s: 0.5,
        }
    );
    // Each group's row of its ten digits, the first 0, and each view's of F1 to F8.
    let digits = [
        Key::Digit0,
        Key::Digit1,
        Key::Digit2,
        Key::Digit3,
        Key::Digit4,
        Key::Digit5,
        Key::Digit6,
        Key::Digit7,
        Key::Digit8,
        Key::Digit9,
    ];
    let of = |keys: &[Key], modifiers| -> Vec<Chord> {
        keys.iter().map(|&key| with(key, modifiers)).collect()
    };
    assert_eq!(keys.group_make, of(&digits, control));
    assert_eq!(keys.group_select, of(&digits, KeyModifiers::NONE));
    assert_eq!(keys.group_add, of(&digits, held(true, false)));
    let functions = [
        Key::F1,
        Key::F2,
        Key::F3,
        Key::F4,
        Key::F5,
        Key::F6,
        Key::F7,
        Key::F8,
    ];
    assert_eq!(keys.view_save, of(&functions, control));
    assert_eq!(keys.view_recall, of(&functions, KeyModifiers::NONE));
    assert_eq!(keys.select_army, [Chord::plain(Key::KeyQ)]);
    assert_eq!(keys.next_worker, [with(Key::ArrowUp, control)]);
    assert_eq!(keys.select_hero, [with(Key::KeyH, control)]);
    assert_eq!(keys.view_base, [Chord::plain(Key::KeyH)]);
    assert_eq!(keys.view_event, [Chord::plain(Key::Space)]);
    assert_eq!(keys.stop, [Chord::plain(Key::KeyS)]);
    assert_eq!(keys.scatter, [with(Key::KeyX, control)]);
    assert_eq!(keys.formation, [with(Key::KeyF, control)]);
    assert_eq!(keys.place_beacon, [with(Key::KeyB, control)]);
    assert_eq!(keys.delete_beacon, [Chord::plain(Key::Delete)]);
    assert_eq!(keys.chat_everyone, [Chord::plain(Key::Enter)]);
    assert_eq!(keys.chat_allies, [Chord::plain(Key::Backspace)]);
    assert_eq!(keys.diplomacy, [Chord::plain(Key::Tab)]);
    // The modes of no key give a right click's modifiers: Control forces, Alt sends waypoints.
    assert_eq!(keys.force_attack, control);
    assert_eq!(
        keys.waypoints,
        KeyModifiers {
            alt: true,
            ..KeyModifiers::NONE
        }
    );
    // The idle worker, which no block maps, takes the game's Control with I.
    assert_eq!(keys.idle_worker, [with(Key::KeyI, control)]);
    // The game has no avatar, no inventory and no shop: their keys are free for its panel.
    assert!(keys.cast.is_empty());
    assert!(keys.learn.is_empty());
    assert!(keys.items.is_empty());
    assert!(keys.shop.is_empty());
    // F5 recalls a view, Space looks at the last radar event and G presses a button, so save,
    // the pause and the perks take Shift; the rest keep the engine's, F9 loading and the arrows
    // scrolling, as the map's arrows hold Control.
    let shift = held(true, false);
    let engine = KeysFile::default();
    assert_eq!(keys.save, [with(Key::F5, shift)]);
    assert_eq!(keys.pause, [with(Key::Space, shift)]);
    assert_eq!(keys.perks, [with(Key::KeyG, shift)]);
    assert_eq!(
        (&keys.load, &keys.scroll_up, &keys.zoom_in),
        (&engine.load, &engine.scroll_up, &engine.zoom_in)
    );
    // With no button on G, the perks keep it; the map's keys alone take none of the engine's
    // but F5 and Space.
    let free = keys_file(&mouse, &english(), &[]).unwrap();
    assert_eq!(free.perks, engine.perks);
    assert_eq!(free.save, [with(Key::F5, shift)]);
    assert_eq!(free.pause, [with(Key::Space, shift)]);
    // A map with no block keeps the engine's keys for every act but those of the map, which take
    // none, and the idle worker's.
    let mut none = CommandMapIni::default();
    none.generate();
    let bare = keys_file(&mouse, &none, &[]).unwrap();
    assert!(bare.group_select.is_empty() && bare.stop.is_empty());
    assert_eq!([bare.force_attack, bare.waypoints], [KeyModifiers::NONE; 2]);
    assert_eq!((&bare.save, &bare.perks), (&engine.save, &engine.perks));
}

#[test]
fn a_row_of_a_hole_or_keys_of_one_chord_twice_fail() {
    let mouse = MouseIni::default();
    // Groups 0 and 2 but not 1: the row's second slot would have no chord.
    let mut text = String::new();
    block(&mut text, "SELECT_TEAM0", "KEY_0", "NONE");
    block(&mut text, "SELECT_TEAM2", "KEY_2", "NONE");
    let mut map = CommandMapIni::default();
    map.read(text.as_bytes()).unwrap();
    let hole = keys_file(&mouse, &map, &[]);
    assert!(
        matches!(
            hole,
            Err(ZeroHourError::KeyRow(MetaEvent::Group(
                GroupEvent::Select,
                1
            )))
        ),
        "{hole:?}"
    );
    // Groups 0 and 1 alone: a row of two.
    let mut text = String::new();
    block(&mut text, "SELECT_TEAM0", "KEY_0", "NONE");
    block(&mut text, "SELECT_TEAM1", "KEY_1", "NONE");
    let mut map = CommandMapIni::default();
    map.read(text.as_bytes()).unwrap();
    let keys = keys_file(&mouse, &map, &[]).unwrap();
    assert_eq!(
        keys.group_select,
        [Chord::plain(Key::Digit0), Chord::plain(Key::Digit1)]
    );
    // Stop and select all both on S.
    let mut text = String::new();
    block(&mut text, "STOP", "KEY_S", "NONE");
    block(&mut text, "SELECT_ALL", "KEY_S", "NONE");
    let mut map = CommandMapIni::default();
    map.read(text.as_bytes()).unwrap();
    let twice = keys_file(&mouse, &map, &[]);
    assert!(
        matches!(twice, Err(ZeroHourError::RepeatedChord(chord)) if chord == Chord::plain(Key::KeyS)),
        "{twice:?}"
    );
}
