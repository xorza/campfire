use campfire_codec::Toml;

use super::*;

#[test]
fn a_file_gives_its_own_chords_and_keeps_the_engine_s_for_the_rest() {
    let text = r#"
        cast = ["KeyA", "Shift+Control+KeyB"]
        stop = []
        orbit = "Alt"
    "#;
    let file: KeysFile = Toml::parse(text).unwrap();
    let both = KeyModifiers {
        shift: true,
        control: true,
        alt: false,
    };
    assert_eq!(
        file.cast,
        [
            Chord::plain(Key::KeyA),
            Chord {
                key: Key::KeyB,
                modifiers: both,
            }
        ]
    );
    assert!(file.stop.is_empty());
    assert_eq!(
        file.orbit,
        KeyModifiers {
            alt: true,
            ..KeyModifiers::NONE
        }
    );
    // A field it does not give is the engine's: the items are 1 to 6.
    let engine = KeysFile::default();
    assert_eq!(file.items, engine.items);
    assert_eq!(file.items.len(), 6);
    assert_ne!(file.cast, engine.cast);
    // The engine's vitals' panel is Control with F10, which no file of Zero Hour's keys takes.
    let control = KeyModifiers {
        control: true,
        ..KeyModifiers::NONE
    };
    let vitals = Chord {
        key: Key::F10,
        modifiers: control,
    };
    assert_eq!(engine.vitals, [vitals]);
    // Each writes as it reads, the engine's own too.
    assert_eq!(Toml::parse::<KeysFile>(&Toml::write(&file)).unwrap(), file);
    assert_eq!(
        Toml::parse::<KeysFile>(&Toml::write(&engine)).unwrap(),
        engine
    );
    assert!(Toml::write(&file).contains(r#""Shift+Control+KeyB""#));
    // A key no chord names, a modifier key, a modifier twice or unknown, a chord of no key,
    // and an unknown field fail to read.
    let refusal = |text: &str| {
        let refused = Toml::parse::<KeysFile>(text).unwrap_err();
        refused.message().to_owned()
    };
    for chord in [
        "KeyÄ",
        "ControlLeft",
        "Control+Control+KeyA",
        "Meta+KeyA",
        "Control+",
        "",
    ] {
        let text = format!("cast = [\"{chord}\"]");
        assert_eq!(
            refusal(&text),
            "a chord is modifiers and a key by name",
            "{chord}"
        );
    }
    assert_eq!(
        refusal("orbit = \"Shift+Shift\""),
        "modifiers are `Shift`, `Control` and `Alt`, each once"
    );
    let fire = refusal("fire = []");
    assert!(fire.starts_with("unknown field `fire`"), "{fire}");
    // A right click's two modifiers read as Zero Hour's import gives them, Control and Alt, and
    // differ: one the other's too, or Shift where the engine's waypoints are Shift, fails.
    let clicks: KeysFile = Toml::parse("force_attack = \"Control\"\nwaypoints = \"Alt\"").unwrap();
    assert_eq!(clicks.force_attack, engine.force_attack);
    assert_eq!(
        [clicks.waypoints, engine.waypoints],
        [
            KeyModifiers {
                alt: true,
                ..KeyModifiers::NONE
            },
            KeyModifiers {
                shift: true,
                ..KeyModifiers::NONE
            }
        ]
    );
    let same = "a right click's force-attack and waypoint modifiers differ";
    assert_eq!(refusal("force_attack = \"Shift\""), same);
    assert_eq!(refusal("force_attack = \"Alt\"\nwaypoints = \"Alt\""), same);
    // A mode of neither gives both none.
    let neither: KeysFile = Toml::parse("force_attack = \"\"\nwaypoints = \"\"").unwrap();
    assert_eq!(
        [neither.force_attack, neither.waypoints],
        [KeyModifiers::NONE; 2]
    );
}

#[test]
fn a_chord_does_one_act() {
    // The selection's acts and the rows of groups and views read and write back; the engine
    // gives them none.
    let text = r#"
        cast = []
        items = []
        select_matching = ["KeyE"]
        scatter = ["Control+KeyX"]
        formation = ["Control+KeyF"]
        place_beacon = ["Control+KeyB"]
        delete_beacon = ["Delete"]
        chat_everyone = ["Enter"]
        chat_allies = ["Backspace"]
        diplomacy = ["Tab"]
        group_make = ["Control+Digit1", "Control+Digit2"]
        group_select = ["Digit1", "Digit2"]
        view_recall = ["F1"]
    "#;
    let file: KeysFile = Toml::parse(text).unwrap();
    assert_eq!(file.select_matching, [Chord::plain(Key::KeyE)]);
    assert_eq!(
        file.group_select,
        [Key::Digit1, Key::Digit2].map(Chord::plain)
    );
    assert_eq!(file.group_make[1].to_string(), "Control+Digit2");
    assert_eq!(file.view_recall, [Chord::plain(Key::F1)]);
    assert_eq!(file.scatter[0].to_string(), "Control+KeyX");
    assert_eq!(file.formation[0].to_string(), "Control+KeyF");
    assert_eq!(file.place_beacon[0].to_string(), "Control+KeyB");
    assert_eq!(file.delete_beacon, [Chord::plain(Key::Delete)]);
    assert_eq!(file.chat_everyone, [Chord::plain(Key::Enter)]);
    assert_eq!(file.chat_allies, [Chord::plain(Key::Backspace)]);
    assert_eq!(file.diplomacy, [Chord::plain(Key::Tab)]);
    assert_eq!(Toml::parse::<KeysFile>(&Toml::write(&file)).unwrap(), file);
    let engine = KeysFile::default();
    let none = [
        &engine.select_army,
        &engine.select_aircraft,
        &engine.select_matching,
        &engine.next_unit,
        &engine.previous_unit,
        &engine.next_worker,
        &engine.previous_worker,
        &engine.idle_worker,
        &engine.select_hero,
        &engine.view_base,
        &engine.view_event,
        &engine.scatter,
        &engine.formation,
        &engine.place_beacon,
        &engine.delete_beacon,
        &engine.chat_everyone,
        &engine.chat_allies,
        &engine.diplomacy,
        &engine.group_make,
        &engine.group_select,
        &engine.group_add,
        &engine.group_view,
        &engine.view_save,
        &engine.view_recall,
    ];
    assert!(none.iter().all(|chords| chords.is_empty()));
    // The engine's 41 chords are each one act's: 4 casts, 4 learns and 6 items; 1 each for
    // stop, drop, shop, perks, pause, save, load, report and the vitals' panel; 2 for each of
    // the speed's steps; 1 for each of the 4 scrolls and 2 for each of the 5 zooms, turns and
    // reset.
    assert_eq!(engine.chords().count(), 4 + 4 + 6 + 9 + 2 * 2 + 4 + 5 * 2);
    assert_eq!(engine.repeated(), None);
    // A file whose first group takes 1, which the engine's items keep, fails, naming 1.
    let refusal = |text: &str| {
        Toml::parse::<KeysFile>(text)
            .unwrap_err()
            .message()
            .to_owned()
    };
    let digit = "the chord `Digit1` does more than one action";
    assert_eq!(refusal(r#"group_select = ["Digit1"]"#), digit);
    // So does a chord of two rows, of an act and a row, and one twice in one list.
    assert_eq!(
        refusal(
            r#"group_select = ["Digit1"]
                   group_add = ["Digit1"]
                   items = []"#
        ),
        digit
    );
    assert_eq!(
        refusal(r#"select_matching = ["KeyQ"]"#),
        "the chord `KeyQ` does more than one action"
    );
    assert_eq!(
        refusal(r#"view_recall = ["F1", "F1"]"#),
        "the chord `F1` does more than one action"
    );
    // A chord with other modifiers is another chord: Shift+1 adds where 1 casts an item.
    let added: KeysFile = Toml::parse(r#"group_add = ["Shift+Digit1"]"#).unwrap();
    assert_eq!(added.repeated(), None);
}

#[test]
fn a_key_reads_by_its_name_and_shows_its_cap() {
    for key in Key::ALL {
        assert_eq!(Key::parse(key.name()), Some(key));
    }
    assert_eq!(Key::ALL.len(), 90);
    let labels = [Key::KeyQ, Key::Digit1, Key::F5, Key::Numpad8].map(Key::label);
    assert_eq!(labels, ["Q", "1", "F5", "Numpad8"]);
    let learn = KeysFile::default().learn[0];
    assert_eq!(
        (learn.to_string(), learn.label().to_string()),
        ("Control+KeyQ".to_owned(), "Control+Q".to_owned())
    );
}
