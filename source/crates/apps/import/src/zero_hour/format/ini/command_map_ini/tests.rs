use super::*;

/// A chord of `key` with `modifiers`.
const fn chord(key: Key, modifiers: KeyModifiers) -> Chord {
    Chord { key, modifiers }
}

#[test]
fn a_block_maps_its_event_and_a_later_one_changes_the_fields_it_gives() {
    let mut map = CommandMapIni::default();
    // `SELECT_ALL` ends with `END`, as the install's does; the hero's modifiers are a pair; stop
    // takes a release; the follow is no event the import converts; force attack begins as Control
    // alone goes down; a group's and a view's carry
    // their digits, a view's of none the game lists passed over.
    map.read(
        b"CommandMap SELECT_ALL\r\n  Key = KEY_Q\r\n  Transition = DOWN\r\n  Modifiers = NONE\r\n  \
          UseableIn = GAME\r\n  Category = SELECTION\r\nEND\r\n\
          CommandMap SELECT_HERO\n  Key = KEY_H\n  Transition = Down\n  Modifiers = SHIFT_CTRL\n  \
          UseableIn = GAME SHELL\nEnd\n\
          CommandMap STOP\n  Key = KEY_S\n  Transition = UP\n  UseableIn = GAME\nEnd\n\
          CommandMap FOLLOW\n  Key = KEY_X\n  UseableIn = GAME\nEnd\n\
          CommandMap BEGIN_FORCEATTACK\n  Key = KEY_NONE\n  Transition = DOWN\n  Modifiers = CTRL\n  \
          UseableIn = GAME\nEnd\n\
          CommandMap SELECT_TEAM0\n  Key = KEY_0\n  UseableIn = GAME\nEnd\n\
          CommandMap VIEW_VIEW8\n  Key = KEY_F8\n  UseableIn = GAME\nEnd\n\
          CommandMap VIEW_VIEW9\n  Key = KEY_F9\n  UseableIn = GAME\nEnd\n\
          CommandMap VIEW_COMMAND_CENTER\n  Key = KEY_H\n  UseableIn = SHELL\nEnd\n",
    )
    .unwrap();
    let control = modifiers(false, true, false);
    let shift_control = modifiers(true, true, false);
    let own = |map: &CommandMapIni, event| map.chord(MetaEvent::Own(event));
    assert_eq!(
        own(&map, OwnEvent::SelectAll),
        Some(Chord::plain(Key::KeyQ))
    );
    assert_eq!(
        own(&map, OwnEvent::SelectHero),
        Some(chord(Key::KeyH, shift_control))
    );
    // A release, and an event of no match, take no chord.
    assert_eq!(own(&map, OwnEvent::Stop), None);
    assert_eq!(own(&map, OwnEvent::ViewCommandCenter), None);
    let group = MetaEvent::Group(GroupEvent::Select, 0);
    assert_eq!(map.chord(group), Some(Chord::plain(Key::Digit0)));
    let view = MetaEvent::View(ViewEvent::Recall, 8);
    assert_eq!(map.chord(view), Some(Chord::plain(Key::F8)));
    assert_eq!(MetaEvent::named("VIEW_VIEW9"), None);
    assert_eq!(MetaEvent::named("VIEW_VIEW0"), None);
    assert_eq!(MetaEvent::named("follow"), None);
    // A mode of no key gives its modifiers and no chord; an event of a key, none; the waypoints,
    // which no block maps, none.
    let force = MetaEvent::Own(OwnEvent::BeginForceAttack);
    assert_eq!(force.to_string(), "BEGIN_FORCEATTACK");
    assert_eq!(map.modifiers(force), Some(control));
    assert_eq!(map.chord(force), None);
    assert_eq!(map.modifiers(MetaEvent::Own(OwnEvent::SelectHero)), None);
    assert_eq!(
        map.modifiers(MetaEvent::Own(OwnEvent::BeginWaypoints)),
        None
    );
    assert_eq!(view.to_string(), "VIEW_VIEW8");
    assert_eq!(group.to_string(), "SELECT_TEAM0");
    // A later file's block changes the key alone: the hero keeps Shift with Control, and the
    // stop's press now goes down, with no modifier.
    map.read(
        b"CommandMap SELECT_HERO\n  Key = KEY_J\nEnd\nCommandMap STOP\n  Transition = DOWN\nEnd\n",
    )
    .unwrap();
    assert_eq!(
        own(&map, OwnEvent::SelectHero),
        Some(chord(Key::KeyJ, shift_control))
    );
    assert_eq!(own(&map, OwnEvent::Stop), Some(Chord::plain(Key::KeyS)));
    // No file maps the idle worker: the game gives it Control with I, and a file's key it keeps.
    assert_eq!(own(&map, OwnEvent::SelectNextIdleWorker), None);
    map.generate();
    let idle = own(&map, OwnEvent::SelectNextIdleWorker);
    assert_eq!(idle, Some(chord(Key::KeyI, control)));
    let mut mapped = CommandMapIni::default();
    mapped
        .read(b"CommandMap SELECT_NEXT_IDLE_WORKER\n  Key = KEY_K\n  UseableIn = GAME\nEnd\n")
        .unwrap();
    mapped.generate();
    let idle = own(&mapped, OwnEvent::SelectNextIdleWorker);
    assert_eq!(idle, Some(Chord::plain(Key::KeyK)));
    // A value no list of the game holds fails, as does a block of another kind.
    for text in [
        &b"CommandMap STOP\n  Key = KEY_OEM\nEnd\n"[..],
        b"CommandMap STOP\n  Modifiers = CTRL_SHIFT\nEnd\n",
        b"CommandMap STOP\n  UseableIn = INTERFACE\nEnd\n",
        b"CommandMap STOP\n  Transition = HELD\nEnd\n",
    ] {
        let read = CommandMapIni::default().read(text);
        assert!(
            matches!(read, Err(IniError::NotListed { line: 2 })),
            "{read:?}"
        );
    }
    assert!(CommandMapIni::default().read(b"Mouse\nEnd\n").is_err());
}
