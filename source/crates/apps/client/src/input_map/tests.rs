use super::*;

#[test]
fn each_key_is_bevy_s_code_of_its_name() {
    for key in Key::ALL {
        assert_eq!(format!("{:?}", code(key)), key.name());
    }
}

#[test]
fn a_chord_is_pressed_with_exactly_its_modifiers() {
    let input = InputMap::default();
    let mut keys = ButtonInput::<KeyCode>::default();
    // Up alone scrolls; with Alt it zooms, and scrolls no more.
    keys.press(KeyCode::ArrowUp);
    assert!(input.is_held(Act::ScrollUp, &keys) && !input.is_held(Act::ZoomIn, &keys));
    keys.press(KeyCode::AltRight);
    assert!(!input.is_held(Act::ScrollUp, &keys) && input.is_held(Act::ZoomIn, &keys));
    // Q casts the first slot; with Control it learns it; with Shift too, it does neither.
    let mut keys = ButtonInput::<KeyCode>::default();
    let first = |row| input.row(row)[0];
    keys.press(KeyCode::KeyQ);
    assert!(InputMap::chord_pressed(first(ChordRow::Cast), &keys));
    assert!(!InputMap::chord_pressed(first(ChordRow::Learn), &keys));
    keys.clear();
    keys.press(KeyCode::ControlLeft);
    keys.release(KeyCode::KeyQ);
    keys.press(KeyCode::KeyQ);
    assert!(!InputMap::chord_pressed(first(ChordRow::Cast), &keys));
    assert!(InputMap::chord_pressed(first(ChordRow::Learn), &keys));
    assert!(input.orbits(&keys));
    keys.press(KeyCode::ShiftLeft);
    assert!(!InputMap::chord_pressed(first(ChordRow::Learn), &keys));
    assert!(!input.orbits(&keys));
    // Shift adds to the selection, Control with it or not; Alt takes the map.
    assert!(input.adds(&keys) && !input.across_map(&keys));
    keys.release(KeyCode::ShiftLeft);
    keys.press(KeyCode::AltLeft);
    assert!(!input.adds(&keys) && input.across_map(&keys));
    // A right click with Control forces an attack, Alt with it or not; with Shift alone it
    // sends a waypoint; with Shift and Control, the force wins; with none, it is plain.
    assert_eq!(input.click_kind(&keys), ClickKind::ForceAttack);
    keys.press(KeyCode::ShiftRight);
    assert_eq!(input.click_kind(&keys), ClickKind::ForceAttack);
    assert!(input.waypoints(&keys));
    keys.release(KeyCode::ControlLeft);
    assert_eq!(input.click_kind(&keys), ClickKind::Waypoint);
    keys.release_all();
    assert_eq!(input.click_kind(&keys), ClickKind::Plain);
    assert!(!input.waypoints(&keys));
    // S stops as it goes down, and held into the next frame stops no more.
    let mut keys = ButtonInput::<KeyCode>::default();
    keys.press(KeyCode::KeyS);
    assert!(input.pressed(Act::Stop, &keys));
    keys.clear();
    assert!(!input.pressed(Act::Stop, &keys) && keys.pressed(KeyCode::KeyS));
}

#[test]
fn the_selection_s_acts_and_rows_take_the_file_s_chords() {
    // The engine's keys give the selection's sets, its groups and its views none.
    let engine = InputMap::default();
    let acts = [
        Act::SelectArmy,
        Act::SelectAircraft,
        Act::SelectMatching,
        Act::NextUnit,
        Act::PreviousUnit,
        Act::NextWorker,
        Act::PreviousWorker,
        Act::IdleWorker,
        Act::SelectHero,
        Act::ViewBase,
        Act::ViewEvent,
        Act::PlaceBeacon,
        Act::DeleteBeacon,
        Act::ChatEveryone,
        Act::ChatAllies,
        Act::Diplomacy,
    ];
    let rows = [
        ChordRow::GroupMake,
        ChordRow::GroupSelect,
        ChordRow::GroupAdd,
        ChordRow::GroupView,
        ChordRow::ViewSave,
        ChordRow::ViewRecall,
    ];
    assert!(acts.iter().all(|&act| engine.chords(act).is_empty()));
    assert!(rows.iter().all(|&row| engine.row(row).is_empty()));
    // A file of each, its act and row by field: Control with 1 makes the first group and
    // does not select it, which 1 alone does.
    let control = KeyModifiers {
        control: true,
        ..KeyModifiers::NONE
    };
    let digits = [Key::Digit1, Key::Digit2];
    let input = InputMap::new(KeysFile {
        cast: Vec::new(),
        learn: Vec::new(),
        items: Vec::new(),
        select_army: vec![Chord::plain(Key::KeyQ)],
        select_matching: vec![Chord::plain(Key::KeyE)],
        idle_worker: vec![Chord {
            key: Key::KeyI,
            modifiers: control,
        }],
        group_make: digits
            .map(|key| Chord {
                key,
                modifiers: control,
            })
            .to_vec(),
        group_select: digits.map(Chord::plain).to_vec(),
        view_recall: vec![Chord::plain(Key::F1)],
        view_event: vec![Chord::plain(Key::Backquote)],
        place_beacon: vec![Chord {
            key: Key::KeyB,
            modifiers: control,
        }],
        delete_beacon: vec![Chord::plain(Key::Delete)],
        chat_everyone: vec![Chord::plain(Key::Enter)],
        chat_allies: vec![Chord::plain(Key::Backspace)],
        diplomacy: vec![Chord::plain(Key::Tab)],
        ..KeysFile::default()
    });
    assert_eq!(input.chords(Act::SelectArmy), [Chord::plain(Key::KeyQ)]);
    assert_eq!(input.chords(Act::ViewEvent), [Chord::plain(Key::Backquote)]);
    assert_eq!(
        input.chords(Act::PlaceBeacon)[0].to_string(),
        "Control+KeyB"
    );
    assert_eq!(input.chords(Act::DeleteBeacon), [Chord::plain(Key::Delete)]);
    assert_eq!(input.chords(Act::ChatEveryone), [Chord::plain(Key::Enter)]);
    assert_eq!(
        input.chords(Act::ChatAllies),
        [Chord::plain(Key::Backspace)]
    );
    assert_eq!(input.chords(Act::Diplomacy), [Chord::plain(Key::Tab)]);
    assert_eq!(input.chords(Act::IdleWorker)[0].to_string(), "Control+KeyI");
    assert_eq!(input.row(ChordRow::ViewRecall), [Chord::plain(Key::F1)]);
    let mut keys = ButtonInput::<KeyCode>::default();
    keys.press(KeyCode::ControlLeft);
    keys.press(KeyCode::Digit1);
    let first = |row| input.row(row)[0];
    assert!(InputMap::chord_pressed(first(ChordRow::GroupMake), &keys));
    assert!(!InputMap::chord_pressed(
        first(ChordRow::GroupSelect),
        &keys
    ));
    // A chord of an act or a row's slot is bound, the engine's stop too, and one of no act,
    // or of other modifiers, is not.
    for chord in [
        Chord::plain(Key::KeyE),
        Chord::plain(Key::Digit2),
        Chord::plain(Key::F1),
        Chord::plain(Key::KeyS),
    ] {
        assert!(input.binds(chord), "{chord}");
    }
    for chord in [
        Chord::plain(Key::KeyD),
        Chord::plain(Key::KeyI),
        Chord::plain(Key::F2),
        Chord {
            key: Key::KeyE,
            modifiers: control,
        },
    ] {
        assert!(!input.binds(chord), "{chord}");
    }
    // Q casts with the engine's keys and selects the army with the file's.
    assert!(engine.binds(Chord::plain(Key::KeyQ)));
    assert!(input.binds(Chord::plain(Key::KeyQ)));
}
