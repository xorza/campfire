use campfire_units::MapPoint;

use super::*;
use crate::zero_hour::format::map::error::Chunk;
use crate::zero_hour::format::map::map_script_list::ScriptGroup;
use crate::zero_hour::format::map::map_script_list::map_script::UnnamedCall;

/// A supply box's money, `ValuePerSupplyBox` of `GameData.ini`.
const BOX: NonZeroU32 = NonZeroU32::new(75).unwrap();

fn param(kind: ParamType, int: i32, text: &str) -> ScriptParam {
    ScriptParam::Value {
        kind,
        int,
        real: 0.0,
        text: text.to_owned(),
    }
}

fn real(value: f32) -> ScriptParam {
    ScriptParam::Value {
        kind: ParamType::Real,
        int: 0,
        real: value,
        text: String::new(),
    }
}

fn counter(name: &str) -> ScriptParam {
    param(ParamType::Counter, 0, name)
}

fn call(kind: &str, params: Vec<ScriptParam>) -> MapScriptCall {
    MapScriptCall {
        kind: kind.to_owned(),
        params,
    }
}

fn script(
    name: &str,
    conditions: Vec<Vec<MapScriptCall>>,
    actions: Vec<MapScriptCall>,
) -> MapScript {
    MapScript {
        name: name.to_owned(),
        active: true,
        one_shot: true,
        easy: true,
        normal: true,
        hard: true,
        subroutine: false,
        delay_s: 0,
        conditions,
        actions,
        actions_false: Vec::new(),
        unnamed: None,
    }
}

fn side(name: &str, faction: &str, scripts: Vec<MapScript>, groups: Vec<ScriptGroup>) -> MapSide {
    MapSide {
        name: name.to_owned(),
        faction: faction.to_owned(),
        scripts: MapScriptList { scripts, groups },
        ..MapSide::default()
    }
}

fn unit(name: Option<&str>) -> PlacedUnitData {
    PlacedUnitData {
        unit_type: DeclaredName::new("wall").unwrap(),
        team: DeclaredName::new("neutral").unwrap(),
        position: MapPoint::Ground([Num::ZERO; 2]),
        angle: Num::ZERO,
        height: Num::ZERO,
        path: None,
        from: None,
        variation: None,
        name: name.map(str::to_owned),
        owner: None,
    }
}

fn kill(name: &str) -> MapScriptCall {
    call("NAMED_KILL", vec![param(ParamType::Unit, 0, name)])
}

fn destroyed(name: &str) -> MapScriptCall {
    call("NAMED_DESTROYED", vec![param(ParamType::Unit, 0, name)])
}

#[test]
fn a_match_runs_the_civilian_sides_and_the_first_again() {
    // The neutral side and America's are dropped; the civilians' and the rain's run in the sides'
    // order, then the civilians' again, as the first human's copy, but for a script of a call that
    // names no kind. Of the units, the wall is the
    // second, 1; the arch is no unit, though an object, a prop, holds its name, and the tower no
    // object at all.
    let walls = ScriptGroup {
        name: "Walls".to_owned(),
        active: true,
        subroutine: false,
        scripts: vec![script(
            "Wall",
            vec![vec![destroyed("Wall")]],
            vec![kill("Arch"), kill("Tower")],
        )],
    };
    let mut old = script("Old", Vec::new(), Vec::new());
    old.unnamed = Some(UnnamedCall {
        chunk: Chunk::Condition,
        version: 3,
    });
    let mut slow = script("Slow", Vec::new(), vec![call("MOVE_CAMERA_TO", Vec::new())]);
    slow.delay_s = 2;
    slow.normal = false;
    let sides = [
        side(
            "",
            "",
            vec![script("Reveal", Vec::new(), Vec::new())],
            Vec::new(),
        ),
        side("PlyrCivilian", "FactionCivilian", vec![slow], vec![walls]),
        side(
            "SkirmishAmerica",
            "FactionAmerica",
            vec![script("Ai", Vec::new(), Vec::new())],
            Vec::new(),
        ),
        side(
            "Rain",
            "FactionCivilian",
            vec![old, script("Flash", Vec::new(), Vec::new())],
            Vec::new(),
        ),
    ];
    let units = [unit(Some("Gate")), unit(Some("Wall")), unit(None)];
    let objects = BTreeSet::from(["Arch".to_owned(), "Gate".to_owned(), "Wall".to_owned()]);
    let names = ScriptNames {
        units: &units,
        objects: &objects,
        box_value: BOX,
    };
    let converted = MapScripts::convert(&sides, names).unwrap();
    let file = converted.file.unwrap();
    let named: Vec<(&str, Option<usize>)> = (file.scripts.iter())
        .map(|entry| (entry.name.as_str(), entry.group))
        .collect();
    assert_eq!(
        named,
        [
            ("Slow", None),
            ("Wall", Some(0)),
            ("Flash", None),
            ("Slow", None),
            ("Wall", Some(1)),
        ]
    );
    assert_eq!(file.groups.len(), 2);
    assert_eq!(file.groups[1].name, "Walls");
    // 2 s of 30 frames each; a script of no normal level is kept, marked.
    assert_eq!(file.scripts[0].delay_frames, 60);
    assert!(!file.scripts[0].normal);
    assert!(file.scripts[1].normal);
    // A kind the mode does not run keeps no parameter, and is written down.
    assert_eq!(
        file.scripts[0].actions,
        [CallEntry {
            kind: "move_camera_to".to_owned(),
            params: Vec::new(),
        }]
    );
    let lost = |name: &str| {
        MapParam::Lost(LostName {
            lost: name.to_owned(),
        })
    };
    let wall = &file.scripts[1];
    assert_eq!(
        wall.conditions,
        [[CallEntry {
            kind: "named_destroyed".to_owned(),
            params: vec![MapParam::Unit(UnitPlace { unit: 1 })],
        }]]
    );
    assert_eq!(
        wall.actions
            .iter()
            .map(|call| &call.params[0])
            .collect::<Vec<_>>(),
        [&lost("Arch"), &lost("Tower")]
    );
    assert_eq!(
        converted.not_run,
        BTreeSet::from(["move_camera_to".to_owned()])
    );
    assert_eq!(converted.no_unit, BTreeSet::from(["Arch".to_owned()]));
    assert_eq!(converted.unnamed, BTreeSet::from(["Old".to_owned()]));
}

#[test]
fn the_last_side_left_keeps_its_scripts_and_a_map_of_none_has_no_file() {
    let objects = BTreeSet::new();
    let names = ScriptNames {
        units: &[],
        objects: &objects,
        box_value: BOX,
    };
    // Of no civilian side, the last side left is kept, and no copy is made.
    let one = [
        side(
            "",
            "",
            vec![script("First", Vec::new(), Vec::new())],
            Vec::new(),
        ),
        side(
            "PlyrAmerica",
            "FactionAmerica",
            vec![script("Last", Vec::new(), Vec::new())],
            Vec::new(),
        ),
    ];
    let file = MapScripts::convert(&one, names).unwrap().file.unwrap();
    let named: Vec<&str> = file
        .scripts
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    assert_eq!(named, ["Last"]);
    // A civilian side of no script runs none.
    let none = [side(
        "PlyrCivilian",
        "FactionCivilian",
        Vec::new(),
        Vec::new(),
    )];
    assert_eq!(
        MapScripts::convert(&none, names).unwrap(),
        MapScripts::default()
    );
}

#[test]
fn a_docks_value_is_the_money_of_its_boxes() {
    // The value 20,000 is 266.67 boxes of 75, so 267, 20,025; 150 is 2 whole, 150; 1 a box, 75;
    // and 0 and below none, 0. The dock is the map's first unit, 0.
    let objects = BTreeSet::new();
    let units = [unit(Some("Dock"))];
    let names = ScriptNames {
        units: &units,
        objects: &objects,
        box_value: BOX,
    };
    let values = [20_000, 150, 1, 0, -5];
    let sets = values.map(|value| {
        let dock = param(ParamType::Unit, 0, "Dock");
        call(
            "WAREHOUSE_SET_VALUE",
            vec![dock, param(ParamType::Int, value, "")],
        )
    });
    let sides = [side(
        "PlyrCivilian",
        "FactionCivilian",
        vec![script("Values", Vec::new(), sets.to_vec())],
        Vec::new(),
    )];
    let converted = MapScripts::convert(&sides, names).unwrap();
    let file = converted.file.unwrap();
    let set: Vec<&[MapParam]> = (file.scripts[0].actions.iter())
        .map(|call| call.params.as_slice())
        .collect();
    let dock = MapParam::Unit(UnitPlace { unit: 0 });
    let amounts = [20_025, 150, 75, 0, 0].map(|amount| [dock.clone(), MapParam::Int(amount)]);
    assert_eq!(
        set,
        amounts
            .iter()
            .map(<[MapParam; 2]>::as_slice)
            .collect::<Vec<_>>()
    );
    assert_eq!(converted.not_run, BTreeSet::new());
}

#[test]
fn counters_scripts_and_sounds_take_their_places_and_reals_their_units() {
    // The rain's lightning, as Eastern Everglades runs it: its counters take their places by
    // their first use, `Between_Flash_Times` 0 and `Flash_Times` 1, in the order a frame meets
    // them; the copy's are its own, 2 and 3, as its qualifier sets its names apart. A script's
    // name is the places of its script and its group: `Reset` the second script, 1, of no group;
    // `Rain` the first group, 0, of no script.
    let lightning = script(
        "Lightning",
        vec![vec![
            call("TIMER_EXPIRED", vec![counter("Between_Flash_Times")]),
            call(
                "COUNTER",
                vec![
                    counter("Flash_Times"),
                    param(ParamType::Comparison, 3, ""),
                    param(ParamType::Int, 0, ""),
                ],
            ),
        ]],
        vec![
            call(
                "CAMERA_FADE_ADD",
                vec![
                    real(0.6),
                    real(0.0),
                    param(ParamType::Int, 1, ""),
                    param(ParamType::Int, 2, ""),
                    param(ParamType::Int, 3, ""),
                ],
            ),
            call(
                "PLAY_SOUND_EFFECT",
                vec![param(ParamType::Sound, 0, "Thunder")],
            ),
            call(
                "AUDIO_OVERRIDE_VOLUME_TYPE",
                vec![param(ParamType::Sound, 0, "Rain"), real(200.0)],
            ),
            call(
                "PLAY_SOUND_EFFECT",
                vec![param(ParamType::Sound, 0, "Thunder")],
            ),
        ],
    );
    let reset = script(
        "Reset",
        Vec::new(),
        vec![
            call(
                "SET_RANDOM_MSEC_TIMER",
                vec![counter("Lightning"), real(15.9), real(30.0)],
            ),
            call(
                "SET_MILLISECOND_TIMER",
                vec![counter("Lightning"), real(0.25)],
            ),
            call("ENABLE_SCRIPT", vec![param(ParamType::Script, 0, "Reset")]),
            call("DISABLE_SCRIPT", vec![param(ParamType::Script, 0, "Rain")]),
            call("ENABLE_SCRIPT", vec![param(ParamType::Script, 0, "None")]),
        ],
    );
    let rain = ScriptGroup {
        name: "Rain".to_owned(),
        active: true,
        subroutine: false,
        scripts: Vec::new(),
    };
    let sides = [side(
        "PlyrCivilian",
        "FactionCivilian",
        vec![lightning, reset],
        vec![rain],
    )];
    let objects = BTreeSet::new();
    let names = ScriptNames {
        units: &[],
        objects: &objects,
        box_value: BOX,
    };
    let converted = MapScripts::convert(&sides, names).unwrap();
    let file = converted.file.unwrap();
    // Two counters and the lightning's timer of each list.
    assert_eq!(file.counters, 6);
    assert_eq!(file.sounds, ["Thunder", "Rain"]);
    let entry = |kind: &str, params: Vec<MapParam>| CallEntry {
        kind: kind.to_owned(),
        params,
    };
    let int = MapParam::Int;
    let decimal = |text: &str| MapParam::Decimal(text.parse().unwrap());
    let places = |script, group| MapParam::Script(ScriptPlaces { script, group });
    assert_eq!(
        file.scripts[0].conditions,
        [[
            entry("timer_expired", vec![int(0)]),
            entry("counter", vec![int(1), MapParam::Operator(">="), int(0)]),
        ]]
    );
    // The fade's 0.6 is the `f32`'s, 0.60000002384185791015625, which a step of 2⁻²⁴ rounds to
    // 10066330 / 2²⁴; its frames 1, 2 and 3 are 33, 66 and 100 ms. The volume of 200 % is 2.
    let six = MapParam::Decimal(Num::from_bits(10_066_330));
    assert_eq!(
        file.scripts[0].actions,
        [
            entry(
                "camera_fade_add",
                vec![six, decimal("0"), int(33), int(66), int(100)]
            ),
            entry("play_sound_effect", vec![int(0)]),
            entry("audio_override_volume_type", vec![int(1), decimal("2")]),
            entry("play_sound_effect", vec![int(0)]),
        ]
    );
    // 15.9 s is cut to 15; 0.25 s is `ceil(0.25 × 1000 × 0.03)`, 8 frames, as 7.5 rounds up.
    assert_eq!(
        file.scripts[1].actions,
        [
            entry("set_random_msec_timer", vec![int(2), int(15), int(30)]),
            entry("set_millisecond_timer", vec![int(2), int(8)]),
            entry("enable_script", vec![places(Some(1), None)]),
            entry("disable_script", vec![places(None, Some(0))]),
            entry("enable_script", vec![places(None, None)]),
        ]
    );
    // The copy's script of the name `Reset` is its own, 3, and its counters too.
    assert_eq!(
        file.scripts[3].actions[2],
        entry("enable_script", vec![places(Some(3), None)])
    );
    assert_eq!(file.scripts[2].conditions[0][1].params[0], int(4));
    assert_eq!(file.scripts[3].actions[0].params[0], int(5));
    // Each sound is the package's of the game's, or lost.
    let thunder = DeclaredName::new("thunder").unwrap();
    let made = BTreeMap::from([
        ("Thunder".to_owned(), Some(thunder.clone())),
        ("Rain".to_owned(), None),
    ]);
    assert_eq!(
        file.named(&made).sounds,
        [
            NamedSound::Sound { sound: thunder },
            NamedSound::Lost(LostName {
                lost: "Rain".to_owned()
            })
        ]
    );
}

#[test]
fn a_parameter_or_a_value_a_kind_does_not_take_is_refused() {
    // A decimal where the kind reads a whole number, a parameter short, one too many, a fade's
    // level past 1, a fade's negative frames, a negative volume, a random timer's negative
    // seconds, and a timer's frames past an `i32`.
    let fade = |level: f32, frames: i32| {
        call(
            "CAMERA_FADE_MULTIPLY",
            vec![
                real(level),
                real(0.0),
                param(ParamType::Int, frames, ""),
                param(ParamType::Int, 0, ""),
                param(ParamType::Int, 0, ""),
            ],
        )
    };
    let wall = || param(ParamType::Unit, 0, "Wall");
    let refused = [
        call("NAMED_DAMAGE", vec![wall(), real(0.0)]),
        call("NAMED_DAMAGE", vec![wall()]),
        call("NAMED_KILL", vec![wall(), wall()]),
        fade(1.5, 0),
        fade(1.0, -1),
        call(
            "AUDIO_OVERRIDE_VOLUME_TYPE",
            vec![param(ParamType::Sound, 0, "Rain"), real(-1.0)],
        ),
        call(
            "SET_RANDOM_MSEC_TIMER",
            vec![counter("Timer"), real(-1.0), real(2.0)],
        ),
        call(
            "SET_MILLISECOND_TIMER",
            vec![counter("Timer"), real(f32::MAX)],
        ),
    ];
    let objects = BTreeSet::new();
    let names = ScriptNames {
        units: &[],
        objects: &objects,
        box_value: BOX,
    };
    for action in refused {
        let sides = [side(
            "PlyrCivilian",
            "FactionCivilian",
            vec![script("Bad", Vec::new(), vec![action.clone()])],
            Vec::new(),
        )];
        let converted = MapScripts::convert(&sides, names);
        assert!(
            matches!(&converted, Err(MapError::ScriptParam(script)) if script == "Bad"),
            "{action:?}: {converted:?}"
        );
    }
    // The bounds themselves are taken.
    let sides = [side(
        "PlyrCivilian",
        "FactionCivilian",
        vec![script("Good", Vec::new(), vec![fade(1.0, 0)])],
        Vec::new(),
    )];
    assert!(MapScripts::convert(&sides, names).is_ok());
}
