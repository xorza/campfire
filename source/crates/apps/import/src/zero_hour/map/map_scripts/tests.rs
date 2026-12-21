use std::f32::consts::FRAC_PI_2;

use campfire_units::{Ground, MapPoint};

use super::*;
use crate::zero_hour::format::ini::game_data_ini::GameDataIni;
use crate::zero_hour::format::map::error::Chunk;
use crate::zero_hour::format::map::map_script_list::ScriptGroup;
use crate::zero_hour::format::map::map_script_list::map_script::UnnamedCall;
use crate::zero_hour::format::map::team_template::{TeamScripts, TeamUnits};
use crate::zero_hour::map::map_scripts::scene_stage::StageWaypoint;

/// A supply box's money, `ValuePerSupplyBox` of `GameData.ini`.
const BOX: NonZeroU32 = NonZeroU32::new(75).unwrap();

/// How long the music's fade takes, the retail file's.
const FADE_MS: u32 = 2000;

/// How long a guard chases a foe, 300 frames.
const CHASE_MS: u32 = 10_000;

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

fn angle(radians: f32) -> ScriptParam {
    ScriptParam::Value {
        kind: ParamType::Angle,
        int: 0,
        real: radians,
        text: String::new(),
    }
}

fn counter(name: &str) -> ScriptParam {
    param(ParamType::Counter, 0, name)
}

fn entry_kind(kind: &str) -> CallEntryKind {
    CallEntryKind::Call(CallKind::named(kind))
}

fn call(kind: &str, params: Vec<ScriptParam>) -> MapScriptCall {
    MapScriptCall {
        kind: CallKind::named(kind),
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
        rail: None,
        variation: None,
        dead: false,
        name: name.map(str::to_owned),
        owner: None,
        params: BTreeMap::new(),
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
    // names no kind. Of the units, the wall is the second, 1; the arch is no unit, though an
    // object, a prop, holds its name, and the tower no object at all. A kind of a side's parameter
    // is not run, as a skirmish's sides name no player.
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
    let destroyed_side = call(
        "PLAYER_ALL_DESTROYED",
        vec![param(ParamType::Side, 0, "<Local Player>")],
    );
    let mut slow = script(
        "Slow",
        vec![vec![destroyed_side]],
        vec![call("SET_CAVE_INDEX", Vec::new())],
    );
    slow.delay_s = 2;
    slow.normal = false;
    slow.hard = false;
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
        music_fade_ms: FADE_MS,
        guard_chase_ms: CHASE_MS,
        shakes: GameDataIni::default().shakes,
        teams: &[],
        templates: &[],
        waypoints: &[],
        areas: &[],
        borders: &[],
        types: &BTreeMap::new(),
        named_types: &BTreeMap::new(),
        delivers: &BTreeSet::new(),
        rules: &RulesNames::default(),
        stage: &SceneStage::default(),
        ai: None,
    };
    let converted = MapScripts::of_skirmish(&sides, names).unwrap();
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
    // 2 s of 30 frames each; a script of the easy level alone is kept, marked.
    assert_eq!(file.scripts[0].delay_frames, 60);
    assert_eq!(file.scripts[0].levels, [true, false, false]);
    assert_eq!(file.scripts[1].levels, [true; 3]);
    // A kind the mode does not run keeps no parameter, and is written down.
    assert_eq!(
        file.scripts[0].actions,
        [CallEntry {
            kind: entry_kind("set_cave_index"),
            params: Vec::new(),
        }]
    );
    // The names take their places by their first use, of the copy too, as a unit's name is
    // no list's: the wall 0, the arch 1, the tower 2.
    let named = |name, unit| MapParam::Unit(UnitPlace { name, unit });
    let wall = &file.scripts[1];
    assert_eq!(
        wall.conditions,
        [[CallEntry {
            kind: entry_kind("named_destroyed"),
            params: vec![named(0, Some(1))],
        }]]
    );
    assert_eq!(
        wall.actions
            .iter()
            .map(|call| &call.params[0])
            .collect::<Vec<_>>(),
        [&named(1, None), &named(2, None)]
    );
    assert_eq!(file.scripts[4].conditions[0][0].params, [named(0, Some(1))]);
    assert_eq!(file.names, 3);
    assert_eq!(
        file.scripts[0].conditions,
        [[CallEntry {
            kind: entry_kind("player_all_destroyed"),
            params: Vec::new(),
        }]]
    );
    assert_eq!(
        converted.not_run,
        BTreeSet::from([
            "set_cave_index".to_owned(),
            "player_all_destroyed".to_owned()
        ])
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
        music_fade_ms: FADE_MS,
        guard_chase_ms: CHASE_MS,
        shakes: GameDataIni::default().shakes,
        teams: &[],
        templates: &[],
        waypoints: &[],
        areas: &[],
        borders: &[],
        types: &BTreeMap::new(),
        named_types: &BTreeMap::new(),
        delivers: &BTreeSet::new(),
        rules: &RulesNames::default(),
        stage: &SceneStage::default(),
        ai: None,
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
    let file = MapScripts::of_skirmish(&one, names).unwrap().file.unwrap();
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
        MapScripts::of_skirmish(&none, names).unwrap(),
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
        music_fade_ms: FADE_MS,
        guard_chase_ms: CHASE_MS,
        shakes: GameDataIni::default().shakes,
        teams: &[],
        templates: &[],
        waypoints: &[],
        areas: &[],
        borders: &[],
        types: &BTreeMap::new(),
        named_types: &BTreeMap::new(),
        delivers: &BTreeSet::new(),
        rules: &RulesNames::default(),
        stage: &SceneStage::default(),
        ai: None,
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
    let converted = MapScripts::of_skirmish(&sides, names).unwrap();
    let file = converted.file.unwrap();
    let set: Vec<&[MapParam]> = (file.scripts[0].actions.iter())
        .map(|call| call.params.as_slice())
        .collect();
    let dock = MapParam::Unit(UnitPlace {
        name: 0,
        unit: Some(0),
    });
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
            call("ADD_TO_MSEC_TIMER", vec![real(0.25), counter("Lightning")]),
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
        music_fade_ms: FADE_MS,
        guard_chase_ms: CHASE_MS,
        shakes: GameDataIni::default().shakes,
        teams: &[],
        templates: &[],
        waypoints: &[],
        areas: &[],
        borders: &[],
        types: &BTreeMap::new(),
        named_types: &BTreeMap::new(),
        delivers: &BTreeSet::new(),
        rules: &RulesNames::default(),
        stage: &SceneStage::default(),
        ai: None,
    };
    let converted = MapScripts::of_skirmish(&sides, names).unwrap();
    let file = converted.file.unwrap();
    // Two counters and the lightning's timer of each list.
    assert_eq!(file.counters, 6);
    assert_eq!(file.cues.sounds, ["Thunder", "Rain"]);
    let entry = |kind: &str, params: Vec<MapParam>| CallEntry {
        kind: entry_kind(kind),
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
    // 15.9 s is cut to 15; 0.25 s is `ceil(0.25 × 1000 × 0.03)`, 8 frames, as 7.5 rounds up, set
    // or added, whose seconds come first.
    assert_eq!(
        file.scripts[1].actions,
        [
            entry("set_random_msec_timer", vec![int(2), int(15), int(30)]),
            entry("set_millisecond_timer", vec![int(2), int(8)]),
            entry("enable_script", vec![places(Some(1), None)]),
            entry("disable_script", vec![places(None, Some(0))]),
            entry("enable_script", vec![places(None, None)]),
            entry("add_to_msec_timer", vec![int(8), int(2)]),
        ]
    );
    // The copy's script of the name `Reset` is its own, 3, and its counters too.
    assert_eq!(
        file.scripts[3].actions[2],
        entry("enable_script", vec![places(Some(3), None)])
    );
    assert_eq!(file.scripts[2].conditions[0][1].params[0], int(4));
    assert_eq!(file.scripts[3].actions[0].params[0], int(5));
}

#[test]
fn the_audio_and_the_captions_take_their_places_and_their_units() {
    let on = |on: bool| param(ParamType::Boolean, i32::from(on), "");
    let music = |name| param(ParamType::Music, 0, name);
    let text = |text| param(ParamType::TextString, 0, text);
    let speech = |name| param(ParamType::Dialog, 0, name);
    let briefing = script(
        "Briefing",
        vec![vec![
            call("HAS_FINISHED_SPEECH", vec![speech("Brief")]),
            call(
                "MUSIC_TRACK_HAS_COMPLETED",
                vec![music("Score"), param(ParamType::Int, 1, "")],
            ),
        ]],
        vec![
            call("SPEECH_PLAY", vec![speech("Orders"), on(true)]),
            // 14 frames are 466 ms, and an engine's tuning is dropped.
            call("CAMERA_BW_MODE_END", vec![param(ParamType::Int, 14, "")]),
            call("SET_FPS_LIMIT", vec![param(ParamType::Int, 30, "")]),
            call(
                "SOUND_PLAY_NAMED",
                vec![text("Alarm"), param(ParamType::Unit, 0, "Base")],
            ),
            call(
                "MUSIC_SET_TRACK",
                vec![music("Silence"), on(true), on(false)],
            ),
            call("MUSIC_SET_TRACK", vec![music("Score"), on(false), on(true)]),
            call(
                "SHOW_MILITARY_CAPTION",
                vec![text("MAP:Brief"), param(ParamType::Int, 8000, "")],
            ),
            call("SOUND_SET_VOLUME", vec![real(25.0)]),
            call("SPEECH_SET_VOLUME", vec![real(150.0)]),
            call("MUSIC_SET_VOLUME", vec![real(-5.0)]),
            call(
                "RADAR_CREATE_EVENT",
                vec![
                    ScriptParam::Point([10.0, 20.0, 3.0]),
                    param(ParamType::RadarEventType, 4, ""),
                ],
            ),
        ],
    );
    let sides = [side(
        "PlyrCivilian",
        "FactionCivilian",
        vec![briefing],
        Vec::new(),
    )];
    let objects = BTreeSet::new();
    let names = ScriptNames {
        units: &[],
        objects: &objects,
        box_value: BOX,
        music_fade_ms: FADE_MS,
        guard_chase_ms: CHASE_MS,
        shakes: GameDataIni::default().shakes,
        teams: &[],
        templates: &[],
        waypoints: &[],
        areas: &[],
        borders: &[],
        types: &BTreeMap::new(),
        named_types: &BTreeMap::new(),
        delivers: &BTreeSet::new(),
        rules: &RulesNames::default(),
        stage: &SceneStage::default(),
        ai: None,
    };
    let file = MapScripts::of_skirmish(&sides, names)
        .unwrap()
        .file
        .unwrap();
    // A speech and a sound named by its text are places of one list, the music and the captions
    // each of their own, by their first use.
    assert_eq!(file.cues.sounds, ["Brief", "Orders", "Alarm"]);
    assert_eq!(file.cues.music, ["Score", "Silence"]);
    assert_eq!(file.cues.captions, ["MAP:Brief"]);
    let int = MapParam::Int;
    let decimal = |text: &str| MapParam::Decimal(text.parse().unwrap());
    let params = |calls: &[CallEntry]| {
        let params = calls.iter().map(|call| call.params.clone());
        params.collect::<Vec<_>>()
    };
    assert_eq!(
        params(&file.scripts[0].conditions[0]),
        [vec![int(0)], vec![int(0), int(1)]]
    );
    let base = MapParam::Unit(UnitPlace {
        name: 0,
        unit: None,
    });
    // A fade takes the 2000 ms of the settings, and none of it 0; a class's volume is a share held
    // within 0 to 1; and the point is on the engine's ground, whose `z` is the original's `-y`.
    let point = [10, -20].map(Num::int);
    assert_eq!(
        params(&file.scripts[0].actions),
        [
            vec![int(1), MapParam::Bool(true)],
            vec![int(466)],
            vec![int(2), base],
            vec![int(1), int(2000), int(0)],
            vec![int(0), int(0), int(2000)],
            vec![int(0), int(8000)],
            vec![decimal("0.25")],
            vec![decimal("1")],
            vec![decimal("0")],
            vec![MapParam::Point(PointParam { point }), int(4)],
        ]
    );
}

#[test]
fn a_parameter_or_a_value_a_kind_does_not_take_is_refused() {
    // A decimal where the kind reads a whole number, a parameter short, one too many, a fade's
    // level past 1, a fade's negative frames, a negative volume, a random timer's negative
    // seconds, a timer's frames past an `i32`, a caption's time below 0, a point past the world's bound, an angle past the
    // game's turns, and a point for a value or a value for a point.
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
    let spawn = |point, angle| {
        call(
            "UNIT_SPAWN_NAMED_LOCATION_ORIENTATION",
            vec![
                wall(),
                param(ParamType::ObjectType, 0, "Wall"),
                param(ParamType::Team, 0, "Walls"),
                point,
                angle,
            ],
        )
    };
    let refused = [
        call("NAMED_DAMAGE", vec![wall(), real(0.0)]),
        call("NAMED_DAMAGE", vec![wall()]),
        call("NAMED_KILL", vec![wall(), wall()]),
        spawn(ScriptParam::Point([f32::MAX, 0.0, 0.0]), angle(0.0)),
        spawn(ScriptParam::Point([0.0; 3]), angle(f32::INFINITY)),
        spawn(angle(0.0), angle(0.0)),
        call("NAMED_KILL", vec![ScriptParam::Point([0.0; 3])]),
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
        call("ADD_TO_MSEC_TIMER", vec![real(f32::MAX), counter("Timer")]),
        call(
            "SHOW_MILITARY_CAPTION",
            vec![
                param(ParamType::TextString, 0, "MAP:Brief"),
                param(ParamType::Int, -1, ""),
            ],
        ),
    ];
    let objects = BTreeSet::new();
    let names = ScriptNames {
        units: &[],
        objects: &objects,
        box_value: BOX,
        music_fade_ms: FADE_MS,
        guard_chase_ms: CHASE_MS,
        shakes: GameDataIni::default().shakes,
        teams: &[],
        templates: &[],
        waypoints: &[],
        areas: &[],
        borders: &[],
        types: &BTreeMap::new(),
        named_types: &BTreeMap::new(),
        delivers: &BTreeSet::new(),
        rules: &RulesNames::default(),
        stage: &SceneStage::default(),
        ai: None,
    };
    for action in refused {
        let sides = [side(
            "PlyrCivilian",
            "FactionCivilian",
            vec![script("Bad", Vec::new(), vec![action.clone()])],
            Vec::new(),
        )];
        let converted = MapScripts::of_skirmish(&sides, names);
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
    assert!(MapScripts::of_skirmish(&sides, names).is_ok());
}

#[test]
fn a_script_run_after_a_script_names_the_team_and_the_unit_it_runs_for() {
    // `<This Team>` and `<This Object>` are what the script runs for, not names of their own, so no
    // name takes a place; a script of no such name is lost; and a tunnel guard chases for the
    // 300 frames of 10 s, its inner attack's and its outer's: 600.
    let team = || param(ParamType::Team, 0, "<This Team>");
    let object = || param(ParamType::Unit, 0, "<This Object>");
    let of = |name| param(ParamType::Script, 0, name);
    let sides = [side(
        "PlyrCivilian",
        "FactionCivilian",
        vec![script(
            "Run",
            Vec::new(),
            vec![
                call(
                    "TEAM_EXECUTE_SEQUENTIAL_SCRIPT_LOOPING",
                    vec![team(), of("Run"), param(ParamType::Int, 3, "")],
                ),
                call("UNIT_EXECUTE_SEQUENTIAL_SCRIPT", vec![object(), of("None")]),
                call("TEAM_GUARD_IN_TUNNEL_NETWORK", vec![team()]),
            ],
        )],
        Vec::new(),
    )];
    let objects = BTreeSet::new();
    let names = ScriptNames {
        units: &[],
        objects: &objects,
        box_value: BOX,
        music_fade_ms: FADE_MS,
        guard_chase_ms: CHASE_MS,
        shakes: GameDataIni::default().shakes,
        teams: &[],
        templates: &[],
        waypoints: &[],
        areas: &[],
        borders: &[],
        types: &BTreeMap::new(),
        named_types: &BTreeMap::new(),
        delivers: &BTreeSet::new(),
        rules: &RulesNames::default(),
        stage: &SceneStage::default(),
        ai: None,
    };
    let converted = MapScripts::of_skirmish(&sides, names).unwrap();
    assert_eq!(converted.not_run, BTreeSet::new());
    let file = converted.file.unwrap();
    assert_eq!(file.names, 0);
    let this = |this| MapParam::This(ThisParam { this });
    let places = |script| {
        MapParam::Script(ScriptPlaces {
            script,
            group: None,
        })
    };
    let entry = |kind: &str, params: Vec<MapParam>| CallEntry {
        kind: entry_kind(kind),
        params,
    };
    assert_eq!(
        file.scripts[0].actions,
        [
            entry(
                "team_execute_sequential_script_looping",
                vec![this(RunsFor::Team), places(Some(0)), MapParam::Int(3)],
            ),
            entry(
                "unit_execute_sequential_script",
                vec![this(RunsFor::Unit), places(None)],
            ),
            entry(
                "team_guard_in_tunnel_network",
                vec![this(RunsFor::Team), MapParam::Int(600)],
            ),
        ]
    );
}

#[test]
fn a_map_of_players_runs_every_sides_list_and_names_its_players() {
    // The neutral side's list, then The_Player's, then GLA's, none copied: `<Local Player>` is the
    // person, The_Player, 0, `<This Player>` the list's own player, none of the neutral side's,
    // and a name of no player is lost.
    let destroyed = |side: &str| {
        call(
            "PLAYER_ALL_DESTROYED",
            vec![param(ParamType::Side, 0, side)],
        )
    };
    let won = script(
        "Won",
        vec![vec![destroyed("GLA"), destroyed("<This Player>")]],
        vec![call("VICTORY", Vec::new())],
    );
    let lost = script(
        "Lost",
        vec![vec![destroyed("<Local Player>")]],
        vec![call("DEFEAT", Vec::new())],
    );
    let gla = script(
        "Gla",
        vec![vec![destroyed("<This Player>"), destroyed("Nobody")]],
        Vec::new(),
    );
    let sides = [
        side("", "", vec![won], Vec::new()),
        side("The_Player", "FactionAmerica", vec![lost], Vec::new()),
        side("GLA", "FactionGLA", vec![gla], Vec::new()),
    ];
    let player = |name: &str, plays| MapPlayerData {
        name: name.to_owned(),
        team: DeclaredName::new("player_1").unwrap(),
        plays,
        picks: BTreeMap::new(),
    };
    let players = [
        player("The_Player", MapPlays::Person),
        player("GLA", MapPlays::Nobody),
    ];
    let objects = BTreeSet::new();
    let names = ScriptNames {
        units: &[],
        objects: &objects,
        box_value: BOX,
        music_fade_ms: FADE_MS,
        guard_chase_ms: CHASE_MS,
        shakes: GameDataIni::default().shakes,
        teams: &[],
        templates: &[],
        waypoints: &[],
        areas: &[],
        borders: &[],
        types: &BTreeMap::new(),
        named_types: &BTreeMap::new(),
        delivers: &BTreeSet::new(),
        rules: &RulesNames::default(),
        stage: &SceneStage::default(),
        ai: None,
    };
    let converted = MapScripts::of_sides(&sides, &players, names).unwrap();
    assert_eq!(converted.not_run, BTreeSet::new());
    let file = converted.file.unwrap();
    let named: Vec<&str> = file
        .scripts
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    assert_eq!(named, ["Won", "Lost", "Gla"]);
    let of = |player| MapParam::Player(PlayerPlace { player });
    let lost = |name: &str| {
        MapParam::Lost(LostName {
            lost: name.to_owned(),
        })
    };
    let params = |at: usize| -> Vec<&MapParam> {
        (file.scripts[at].conditions[0].iter())
            .map(|call| &call.params[0])
            .collect()
    };
    assert_eq!(params(0), [&of(1), &lost("<This Player>")]);
    assert_eq!(params(1), [&of(0)]);
    assert_eq!(params(2), [&of(1), &lost("Nobody")]);
    assert_eq!(file.scripts[0].actions[0].kind.name(), "victory");
    assert_eq!(file.scripts[1].actions[0].kind.name(), "defeat");
    assert_eq!(
        file.scripts[0].conditions[0][0].kind.name(),
        "player_all_destroyed"
    );
}

#[test]
fn buttons_sciences_and_presses_take_their_places_and_an_availability_its_number() {
    // The removal of Tank from Factory is the button 0, again when another call names it; its add
    // at place 3 another, 1; an add at no place of a set, 0 or 19, names none. The sciences take
    // their places by their first use, and an availability its number, whatever its case; one of
    // another word is refused. A press of a button and the firing of a power, of one name too, are
    // each a press of its place, the button's the same at a unit's and at a team's. A set of
    // attack priorities takes its place by its first use too, of its name's case; past 255 sets,
    // the script engine's 256 less its default, one is -1.
    let remove = || {
        let params = vec![
            param(ParamType::CommandButton, 0, "Command_Tank"),
            param(ParamType::ObjectType, 0, "Factory"),
        ];
        call("COMMANDBAR_REMOVE_BUTTON_OBJECTTYPE", params)
    };
    let add = |place| {
        let mut added = remove();
        added.kind = CallKind::named("COMMANDBAR_ADD_BUTTON_OBJECTTYPE_SLOT");
        added.params.push(param(ParamType::Int, place, ""));
        added
    };
    let science = |name, availability| {
        let params = vec![
            param(ParamType::Side, 0, "The_Player"),
            param(ParamType::Science, 0, name),
            param(ParamType::ScienceAvailability, 0, availability),
        ];
        call("PLAYER_SCIENCE_AVAILABILITY", params)
    };
    let tank = || param(ParamType::Unit, 0, "Tank");
    let nowhere = || param(ParamType::Waypoint, 0, "Nowhere");
    let default = |set: &str, priority| {
        let params = vec![
            param(ParamType::AttackPrioritySet, 0, set),
            param(ParamType::Int, priority, ""),
        ];
        call("SET_DEFAULT_ATTACK_PRIORITY", params)
    };
    let player = MapPlayerData {
        name: "The_Player".to_owned(),
        team: DeclaredName::new("player_1").unwrap(),
        plays: MapPlays::Person,
        picks: BTreeMap::new(),
    };
    let names = ScriptNames {
        units: &[],
        objects: &BTreeSet::new(),
        box_value: BOX,
        music_fade_ms: FADE_MS,
        guard_chase_ms: CHASE_MS,
        shakes: GameDataIni::default().shakes,
        teams: &[],
        templates: &[],
        waypoints: &[],
        areas: &[],
        borders: &[],
        types: &BTreeMap::new(),
        named_types: &BTreeMap::new(),
        delivers: &BTreeSet::new(),
        rules: &RulesNames::default(),
        stage: &SceneStage::default(),
        ai: None,
    };
    let convert = |actions| {
        let run = script("Run", Vec::new(), actions);
        let sides = [side("The_Player", "FactionAmerica", vec![run], Vec::new())];
        let converted = MapScripts::of_sides(&sides, std::slice::from_ref(&player), names)?;
        Ok::<_, MapError>(converted.file.unwrap())
    };
    let file = convert(vec![
        remove(),
        add(3),
        remove(),
        add(0),
        add(19),
        science("SCIENCE_B", "Hidden"),
        science("SCIENCE_A", "available"),
        science("SCIENCE_B", "Disabled"),
        call(
            "NAMED_FIRE_SPECIAL_POWER_AT_WAYPOINT",
            vec![
                tank(),
                param(ParamType::SpecialPower, 0, "Storm"),
                nowhere(),
            ],
        ),
        call(
            "NAMED_USE_COMMANDBUTTON_ABILITY",
            vec![tank(), param(ParamType::CommandButtonAbility, 0, "Storm")],
        ),
        call(
            "TEAM_USE_COMMANDBUTTON_ABILITY_AT_WAYPOINT",
            vec![
                param(ParamType::Team, 0, "Gone"),
                param(ParamType::CommandButtonAllAbilities, 0, "Storm"),
                nowhere(),
            ],
        ),
        call(
            "NAMED_SET_SPECIAL_POWER_COUNTDOWN",
            vec![
                tank(),
                param(ParamType::SpecialPower, 0, "Storm"),
                param(ParamType::Int, 5, ""),
            ],
        ),
        default("Siege", 2),
        default("siege", 3),
        call(
            "NAMED_APPLY_ATTACK_PRIORITY_SET",
            vec![tank(), param(ParamType::AttackPrioritySet, 0, "Siege")],
        ),
    ])
    .unwrap();
    let storm = || "Storm".to_owned();
    assert_eq!(
        file.cues.presses,
        [ScriptPress::Power(storm()), ScriptPress::Button(storm())]
    );
    let button = |place| ScriptButton {
        object: "Factory".to_owned(),
        button: "Command_Tank".to_owned(),
        place,
    };
    assert_eq!(file.cues.buttons, [button(None), button(Some(3))]);
    assert_eq!(file.cues.sciences, ["SCIENCE_B", "SCIENCE_A"]);
    let int = MapParam::Int;
    let button = |button| MapParam::Button(ButtonPlace { button });
    let lost = || {
        MapParam::Lost(LostName {
            lost: "Command_Tank".to_owned(),
        })
    };
    let person = || MapParam::Player(PlayerPlace { player: 0 });
    let unit = || {
        MapParam::Unit(UnitPlace {
            name: 0,
            unit: None,
        })
    };
    let press = |press| MapParam::Press(PressPlace { press });
    let gone = |lost: &str| {
        MapParam::Lost(LostName {
            lost: lost.to_owned(),
        })
    };
    let params: Vec<Vec<MapParam>> = (file.scripts[0].actions.iter())
        .map(|call| call.params.clone())
        .collect();
    assert_eq!(
        params,
        [
            vec![button(0)],
            vec![button(1)],
            vec![button(0)],
            vec![lost()],
            vec![lost()],
            vec![person(), int(0), int(2)],
            vec![person(), int(1), int(0)],
            vec![person(), int(0), int(1)],
            vec![unit(), press(0), gone("Nowhere")],
            vec![unit(), press(1)],
            vec![gone("Gone"), press(1), gone("Nowhere")],
            vec![unit(), press(0), int(5)],
            vec![int(0), int(2)],
            vec![int(1), int(3)],
            vec![unit(), int(0)],
        ]
    );
    let sets = (0..=255)
        .map(|at| default(&format!("Set{at}"), 1))
        .collect();
    let file = convert(sets).unwrap();
    let last = |at: usize| file.scripts[0].actions[at].params[0].clone();
    assert_eq!([last(254), last(255)], [int(254), int(-1)]);
    assert_eq!(
        convert(vec![science("SCIENCE_A", "Gone")]),
        Err(MapError::ScriptParam("Run".to_owned()))
    );
}

#[test]
fn a_car_bombs_status_is_its_sets_tag_and_a_wrecks_time_its_whole_frames() {
    // 10 s stay 300 frames, 10,000 ms; 0.01 s, no whole frame, none; 0.05 s 1.5, so 1 frame, 33
    // ms; and -1 is the wreck's own time. A status no tag says is lost, and written down.
    let status = |status| {
        let params = vec![
            param(ParamType::Unit, 0, "Truck"),
            param(ParamType::ObjectStatus, 0, status),
        ];
        call("UNIT_HAS_OBJECT_STATUS", params)
    };
    let wreck = |seconds| call("SCRIPTING_OVERRIDE_HULK_LIFETIME", vec![real(seconds)]);
    let run = script(
        "Run",
        vec![vec![status("IS_CARBOMB"), status("IS_FIRING_WEAPON")]],
        [10.0, 0.01, 0.05, 0.0, -1.0].map(wreck).to_vec(),
    );
    let sides = [side(
        "PlyrCivilian",
        "FactionCivilian",
        vec![run],
        Vec::new(),
    )];
    let rules = RulesNames::default();
    let names = ScriptNames {
        units: &[],
        objects: &BTreeSet::new(),
        box_value: BOX,
        music_fade_ms: FADE_MS,
        guard_chase_ms: CHASE_MS,
        shakes: GameDataIni::default().shakes,
        teams: &[],
        templates: &[],
        waypoints: &[],
        areas: &[],
        borders: &[],
        types: &BTreeMap::new(),
        named_types: &BTreeMap::new(),
        delivers: &BTreeSet::new(),
        rules: &rules,
        stage: &SceneStage::default(),
        ai: None,
    };
    let converted = MapScripts::of_skirmish(&sides, names).unwrap();
    let file = converted.file.unwrap();
    let truck = MapParam::Unit(UnitPlace {
        name: 0,
        unit: None,
    });
    let car_bomb = rules.set_condition(SetKind::Weapon, SetCondition::CarBomb);
    let params = |calls: &[CallEntry]| {
        let params = calls.iter().map(|call| call.params.clone());
        params.collect::<Vec<_>>()
    };
    assert_eq!(
        params(&file.scripts[0].conditions[0]),
        [
            vec![
                truck.clone(),
                MapParam::Tag(TagName {
                    tag: car_bomb.clone()
                })
            ],
            vec![
                truck,
                MapParam::Lost(LostName {
                    lost: "IS_FIRING_WEAPON".to_owned()
                })
            ],
        ]
    );
    assert_eq!(
        params(&file.scripts[0].actions),
        [10_000, 0, 33, 0, -1].map(|ms| vec![MapParam::Int(ms)])
    );
    let lost = "unit_has_object_status IS_FIRING_WEAPON".to_owned();
    assert_eq!(converted.not_run, BTreeSet::from([lost]));
}

#[test]
fn flags_subroutines_and_regards_take_their_places() {
    // The_Player names GLA an enemy, and GLA names The_Player nothing, so The_Player regards GLA
    // as an enemy, 0, and GLA it as neutral, 1; each regards itself an ally, 2. `Done` is the
    // first flag, 0, `Seen` the second, 1; `Sub` the subroutine script of place 0, and `Folder`
    // the group of place 0, whose two scripts are the places 2 and 3, past `Init`, 1.
    let flag = |name: &str| param(ParamType::Flag, 0, name);
    let truth = |value| param(ParamType::Boolean, value, "");
    let tank = || param(ParamType::Unit, 0, "Tank");
    let side_of = |name: &str| param(ParamType::Side, 0, name);
    let mut sub = script("Sub", Vec::new(), vec![call("NO_OP", Vec::new())]);
    sub.subroutine = true;
    let init = script(
        "Init",
        vec![vec![
            call("FLAG", vec![flag("Done"), truth(0)]),
            call("NAMED_NOT_DESTROYED", vec![tank()]),
            call("NAMED_OWNED_BY_PLAYER", vec![tank(), side_of("GLA")]),
            call(
                "NAMED_ATTACKED_BY_PLAYER",
                vec![tank(), side_of("<Local Player>")],
            ),
        ]],
        vec![
            call("SET_FLAG", vec![flag("Done"), truth(1)]),
            call("SET_FLAG", vec![flag("Seen"), truth(7)]),
            call(
                "CALL_SUBROUTINE",
                vec![param(ParamType::ScriptSubroutine, 0, "Sub")],
            ),
            call(
                "CALL_SUBROUTINE",
                vec![param(ParamType::ScriptSubroutine, 0, "Folder")],
            ),
            call(
                "PLAYER_RELATES_PLAYER",
                vec![
                    side_of("<This Player>"),
                    side_of("GLA"),
                    param(ParamType::Relation, 2, ""),
                ],
            ),
            call(
                "NAMED_SET_ATTITUDE",
                vec![tank(), param(ParamType::AiMood, -2, "")],
            ),
            call(
                "NAMED_SET_ATTITUDE",
                vec![tank(), param(ParamType::AiMood, 5, "")],
            ),
        ],
    );
    let folder = ScriptGroup {
        name: "Folder".to_owned(),
        active: true,
        subroutine: true,
        scripts: vec![
            script("First", Vec::new(), Vec::new()),
            script("Second", Vec::new(), Vec::new()),
        ],
    };
    let player_side = MapSide {
        enemies: vec!["GLA".to_owned()],
        ..side(
            "The_Player",
            "FactionAmerica",
            vec![sub, init],
            vec![folder],
        )
    };
    let sides = |relates: i32| {
        let mut gla = side("GLA", "FactionGLA", Vec::new(), Vec::new());
        gla.scripts.scripts.push(script(
            "Relates",
            Vec::new(),
            vec![call(
                "PLAYER_RELATES_PLAYER",
                vec![
                    side_of("GLA"),
                    side_of("The_Player"),
                    param(ParamType::Relation, relates, ""),
                ],
            )],
        ));
        [player_side.clone(), gla]
    };
    let player = |name: &str, plays| MapPlayerData {
        name: name.to_owned(),
        team: DeclaredName::new("player_1").unwrap(),
        plays,
        picks: BTreeMap::new(),
    };
    let players = [
        player("The_Player", MapPlays::Person),
        player("GLA", MapPlays::Nobody),
    ];
    let units = [unit(Some("Tank"))];
    let objects = BTreeSet::new();
    let names = ScriptNames {
        units: &units,
        objects: &objects,
        box_value: BOX,
        music_fade_ms: FADE_MS,
        guard_chase_ms: CHASE_MS,
        shakes: GameDataIni::default().shakes,
        teams: &[],
        templates: &[],
        waypoints: &[],
        areas: &[],
        borders: &[],
        types: &BTreeMap::new(),
        named_types: &BTreeMap::new(),
        delivers: &BTreeSet::new(),
        rules: &RulesNames::default(),
        stage: &SceneStage::default(),
        ai: None,
    };
    let converted = MapScripts::of_sides(&sides(0), &players, names).unwrap();
    assert_eq!(converted.not_run, BTreeSet::new());
    let file = converted.file.unwrap();
    assert_eq!(file.flags, 2);
    assert_eq!(file.regards, [[2, 0], [1, 2]]);
    let groups: Vec<[usize; 2]> = (file.groups.iter())
        .map(|group| [group.start, group.end])
        .collect();
    assert_eq!(groups, [[2, 4]]);
    let entry = |kind: &str, params: Vec<MapParam>| CallEntry {
        kind: entry_kind(kind),
        params,
    };
    let int = MapParam::Int;
    let the_tank = || {
        MapParam::Unit(UnitPlace {
            name: 0,
            unit: Some(0),
        })
    };
    let of = |player| MapParam::Player(PlayerPlace { player });
    let places = |script, group| MapParam::Script(ScriptPlaces { script, group });
    // A mood is its stance, a value past the moods the normal one's.
    let stance = |name: &str| {
        MapParam::Stance(StanceName {
            stance: DeclaredName::new(name).unwrap(),
        })
    };
    assert_eq!(
        file.scripts[1].conditions,
        [[
            entry("flag", vec![int(0), MapParam::Bool(false)]),
            entry("named_not_destroyed", vec![the_tank()]),
            entry("named_owned_by_player", vec![the_tank(), of(1)]),
            entry("named_attacked_by_player", vec![the_tank(), of(0)]),
        ]]
    );
    assert_eq!(
        file.scripts[1].actions,
        [
            entry("set_flag", vec![int(0), MapParam::Bool(true)]),
            entry("set_flag", vec![int(1), MapParam::Bool(true)]),
            entry("call_subroutine", vec![places(Some(0), None)]),
            entry("call_subroutine", vec![places(None, Some(0))]),
            entry("player_relates_player", vec![of(0), of(1), int(2)]),
            entry("named_set_attitude", vec![the_tank(), stance("sleep")]),
            entry("named_set_attitude", vec![the_tank(), stance("normal")]),
        ]
    );
    assert_eq!(file.scripts[0].actions, [entry("no_op", Vec::new())]);
    // `Sub` is a subroutine and `Init` reads a unit, so neither sleeps; `First`, `Second` and
    // `Relates`, of no condition, do.
    let sleeps: Vec<bool> = file.scripts.iter().map(|script| script.sleeps).collect();
    assert_eq!(sleeps, [false, false, true, true, true]);
    // A relation of no `Relationship`, past `ALLIES`, is refused.
    let converted = MapScripts::of_sides(&sides(3), &players, names);
    assert!(
        matches!(&converted, Err(MapError::ScriptParam(script)) if script == "Relates"),
        "{converted:?}"
    );
}

#[test]
fn units_the_scripts_make_and_move_name_their_teams_waypoints_and_types() {
    // Of the map's teams, `Convoy` is the first the scripts name, 0, and `Raiders` the second, 1,
    // and `Idle` none, so the file holds no `Idle`; `Gate` is the waypoint of place 1,
    // past `Start`; `Humvee` the package's `usa_humvee`, and `Ghost` a template it made none of,
    // written down; `Nowhere` names no team and no waypoint. `Lead` is the first name, 0, of no
    // unit the map places. A path's label is lower case.
    let team = |name: &str, player| TeamEntry {
        name: name.to_owned(),
        team: DeclaredName::new("player_1").unwrap(),
        player,
        units: vec![0],
        singleton: false,
        kept: false,
        on_create: None,
        members: Vec::new(),
        reinforcement: None,
        ai: None,
        stance: None,
    };
    let teams = [
        team("Raiders", Some(0)),
        team("Idle", None),
        team("Convoy", None),
    ];
    let waypoints = ["Start".to_owned(), "Gate".to_owned()];
    let humvee = DeclaredName::new("usa_humvee").unwrap();
    let types = BTreeMap::from([
        ("Humvee".to_owned(), Some(humvee.clone())),
        ("Ghost".to_owned(), None),
    ]);
    let lead = || param(ParamType::Unit, 0, "Lead");
    let of_type = |name: &str| param(ParamType::ObjectType, 0, name);
    let team_named = |name: &str| param(ParamType::Team, 0, name);
    let at = |name: &str| param(ParamType::Waypoint, 0, name);
    let path = |label: &str| param(ParamType::WaypointPath, 0, label);
    let flag = |name: &str| {
        call(
            "UNIT_AFFECT_OBJECT_PANEL_FLAGS",
            vec![
                lead(),
                param(ParamType::ObjectPanelFlag, 0, name),
                param(ParamType::Boolean, 1, ""),
            ],
        )
    };
    let actions = vec![
        call(
            "CREATE_NAMED_ON_TEAM_AT_WAYPOINT",
            vec![lead(), of_type("Humvee"), team_named("Convoy"), at("Gate")],
        ),
        call(
            "CREATE_UNNAMED_ON_TEAM_AT_WAYPOINT",
            vec![of_type("Ghost"), team_named("Nowhere"), at("Nowhere")],
        ),
        call(
            "CREATE_NAMED_ON_TEAM_AT_WAYPOINT",
            vec![
                lead(),
                of_type("Humvee"),
                team_named("Raiders"),
                at("Start"),
            ],
        ),
        call(
            "TEAM_FOLLOW_WAYPOINTS",
            vec![
                team_named("Convoy"),
                path("Road_East"),
                param(ParamType::Boolean, 1, ""),
            ],
        ),
        call("NAMED_FOLLOW_WAYPOINTS_EXACT", vec![lead(), path("Road")]),
        call(
            "TEAM_MERGE_INTO_TEAM",
            vec![team_named("Raiders"), team_named("Convoy")],
        ),
        call("MOVE_NAMED_UNIT_TO", vec![lead(), at("Start")]),
        call(
            "TEAM_SET_OVERRIDE_RELATION_TO_TEAM",
            vec![
                team_named("Raiders"),
                team_named("Nowhere"),
                param(ParamType::Relation, 2, ""),
            ],
        ),
        // (120.5, 30.25) east and north, 7 up, is (120.5, −30.25) of the engine's ground, and
        // −π/2 radians −90°, as its `f32` holds it.
        call(
            "UNIT_SPAWN_NAMED_LOCATION_ORIENTATION",
            vec![
                lead(),
                of_type("Humvee"),
                team_named("Convoy"),
                ScriptParam::Point([120.5, 30.25, 7.0]),
                angle(-FRAC_PI_2),
            ],
        ),
        call(
            "NAMED_SET_HELD",
            vec![lead(), param(ParamType::Boolean, 1, "")],
        ),
        // A flag names its modifier and the value that holds it; one of no modifier is lost.
        flag("Enabled"),
        flag("Player Targetable"),
        flag("AI Recruitable"),
        flag("Unsellable"),
    ];
    let players = [MapPlayerData {
        name: "The_Player".to_owned(),
        team: DeclaredName::new("player_1").unwrap(),
        plays: MapPlays::Person,
        picks: BTreeMap::new(),
    }];
    let sides = [side(
        "The_Player",
        "FactionAmerica",
        vec![script("Make", Vec::new(), actions)],
        Vec::new(),
    )];
    let objects = BTreeSet::new();
    let names = ScriptNames {
        units: &[],
        objects: &objects,
        box_value: BOX,
        music_fade_ms: FADE_MS,
        guard_chase_ms: CHASE_MS,
        shakes: GameDataIni::default().shakes,
        teams: &teams,
        templates: &[],
        waypoints: &waypoints,
        areas: &[],
        borders: &[],
        types: &types,
        named_types: &BTreeMap::new(),
        delivers: &BTreeSet::new(),
        rules: &RulesNames::default(),
        stage: &SceneStage::default(),
        ai: None,
    };
    assert_eq!(
        MapScripts::object_types(&sides, true),
        BTreeSet::from(["Ghost", "Humvee"])
    );
    assert_eq!(MapScripts::object_types(&sides, false), BTreeSet::new());
    let converted = MapScripts::of_sides(&sides, &players, names).unwrap();
    assert_eq!(converted.not_run, BTreeSet::new());
    assert_eq!(converted.no_type, BTreeSet::from(["Ghost".to_owned()]));
    let file = converted.file.unwrap();
    assert_eq!(file.teams, [teams[2].clone(), teams[0].clone()]);
    assert_eq!(file.names, 1);
    let lead = || {
        MapParam::Unit(UnitPlace {
            name: 0,
            unit: None,
        })
    };
    let of_team = |team| MapParam::Team(TeamPlace { team });
    let lost = |name: &str| {
        MapParam::Lost(LostName {
            lost: name.to_owned(),
        })
    };
    let humvee = || {
        MapParam::Type(TypeName {
            unit_type: humvee.clone(),
        })
    };
    let path = |label: &str| {
        MapParam::Path(PathLabel {
            path: label.to_owned(),
        })
    };
    let params: Vec<&[MapParam]> = (file.scripts[0].actions.iter())
        .map(|call| call.params.as_slice())
        .collect();
    let at = |waypoint| MapParam::Waypoint(WaypointPlace { waypoint });
    let held = |modifier, when| MapParam::Flag(FlagModifier { modifier, when });
    assert_eq!(
        params,
        [
            &[lead(), humvee(), of_team(0), at(1)][..],
            &[lost("Ghost"), lost("Nowhere"), lost("Nowhere")],
            &[lead(), humvee(), of_team(1), at(0)],
            &[of_team(0), path("road_east"), MapParam::Bool(true)],
            &[lead(), path("road")],
            &[of_team(1), of_team(0)],
            &[lead(), at(0)],
            &[of_team(1), lost("Nowhere"), MapParam::Int(2)],
            &[
                lead(),
                humvee(),
                of_team(0),
                MapParam::Point(PointParam {
                    point: [Num::int(120) + Num::HALF, -(Num::int(30) + Num::HALF / 2)]
                }),
                // The `f32` nearest π/2 is 90.0000025°, 42 steps of 2⁻²⁴ past 90.
                MapParam::Decimal(-(Num::int(90) + Num::from_bits(42))),
            ],
            &[lead(), MapParam::Bool(true)],
            &[lead(), held("script_disabled", false), MapParam::Bool(true)],
            &[lead(), held("targetable", true), MapParam::Bool(true)],
            &[lead(), held("unrecruitable", false), MapParam::Bool(true)],
            &[lead(), lost("Unsellable"), MapParam::Bool(true)],
        ]
    );
}

#[test]
fn a_team_brings_its_reinforcement_runs_its_creation_and_holds_its_scripts_instances() {
    // `Wave`, of 3 at most, brings 2 Humvees, of which a build requires 1, and a `Ghost`, a
    // template the package made none of, written down and left out, from `Start`, in a Humvee
    // that leaves, and runs `Arrived` as it is made; its side builds it at priority 5, in 300
    // frames, at its home `Gate`, and recruits from it; `Guard`'s build takes all the time it
    // needs, of no home, and its units are not recruited, as no template says they are; `Guard`, a singleton, brings 1 Humvee from its destination, `Nowhere` naming no
    // waypoint; `teamThe_Player`, the player's own, stays once empty; `Drop` brings 1 Humvee from
    // `Start` in a `Plane` that delivers its payload from the air, written down, which brings it
    // at its destination with no transport; and `Lone`, of 1 at most, counts as a singleton. `Watch`'s conditions name `Lone` then `Wave` then `Guard`: of them it
    // runs for `Wave`'s instances, the one of several; `Hold`'s name `Lone` and `Guard`, so it
    // runs for `Guard`'s, the last of one; `Make` names none. No run kind names `Lone`, as the
    // mode does not run `TEAM_CREATED`, so the file holds no `Lone`.
    let humvee = DeclaredName::new("usa_humvee").unwrap();
    let member = |unit_type: &DeclaredName, least, most| TeamMember {
        unit_type: unit_type.clone(),
        least,
        most,
    };
    let base = |name: &str| TeamEntry {
        name: name.to_owned(),
        team: DeclaredName::new("player_1").unwrap(),
        player: Some(0),
        units: Vec::new(),
        singleton: false,
        kept: false,
        on_create: None,
        members: Vec::new(),
        reinforcement: None,
        ai: None,
        stance: None,
    };
    // The scripts name `teamThe_Player`, so the file holds `Camp`, a team of its player's with a
    // placed unit that no script names, after those they do; `Empty`, of none, and `Foe`, another
    // player's, it leaves out.
    let mut teams = [
        "Wave",
        "Guard",
        "teamThe_Player",
        "Drop",
        "Lone",
        "Camp",
        "Empty",
        "Foe",
    ]
    .map(base);
    teams[5].units = vec![3];
    teams[7].units = vec![4];
    teams[7].player = Some(1);
    let units = |kind: &str, least, most| TeamUnits {
        kind: kind.to_owned(),
        least,
        most,
    };
    let templates = [
        TeamTemplate {
            name: "Wave".to_owned(),
            owner: "The_Player".to_owned(),
            units: vec![units("Humvee", 1, 2), units("Ghost", 0, 1)],
            priority: 5,
            priority_rise: 2,
            priority_fall: 1,
            most_instances: 3,
            production_condition: "Make".to_owned(),
            executes_actions_on_create: true,
            auto_reinforce: true,
            recruitable: true,
            home: "Gate".to_owned(),
            initial_idle_frames: 300,
            scripts: TeamScripts {
                on_create: "Arrived".to_owned(),
                ..TeamScripts::default()
            },
            transport: "Humvee".to_owned(),
            origin: "Start".to_owned(),
            transports_exit: true,
            ..TeamTemplate::default()
        },
        TeamTemplate {
            name: "Guard".to_owned(),
            owner: "The_Player".to_owned(),
            units: vec![units("Humvee", 0, 1)],
            most_instances: 5,
            production_condition: "Missing".to_owned(),
            singleton: true,
            origin: "Nowhere".to_owned(),
            ..TeamTemplate::default()
        },
        TeamTemplate {
            name: "teamThe_Player".to_owned(),
            owner: "The_Player".to_owned(),
            most_instances: 5,
            ..TeamTemplate::default()
        },
        TeamTemplate {
            name: "Drop".to_owned(),
            owner: "The_Player".to_owned(),
            units: vec![units("Humvee", 0, 1)],
            most_instances: 5,
            transport: "Plane".to_owned(),
            origin: "Start".to_owned(),
            ..TeamTemplate::default()
        },
        TeamTemplate {
            name: "Lone".to_owned(),
            owner: "The_Player".to_owned(),
            most_instances: 1,
            ..TeamTemplate::default()
        },
    ];
    let waypoints = ["Gate".to_owned(), "Start".to_owned()];
    let types = BTreeMap::from([
        ("Humvee".to_owned(), Some(humvee.clone())),
        ("Ghost".to_owned(), None),
    ]);
    let team_named = |name: &str| param(ParamType::Team, 0, name);
    let named = |names: &[&str]| {
        vec![
            (names.iter())
                .map(|name| call("TEAM_CREATED", vec![team_named(name)]))
                .collect(),
        ]
    };
    let make = vec![
        call(
            "CREATE_REINFORCEMENT_TEAM",
            vec![team_named("Wave"), param(ParamType::Waypoint, 0, "Gate")],
        ),
        call("TEAM_STOP", vec![team_named("Guard")]),
        call("TEAM_STOP", vec![team_named("teamThe_Player")]),
        call(
            "CREATE_REINFORCEMENT_TEAM",
            vec![team_named("Drop"), param(ParamType::Waypoint, 0, "Gate")],
        ),
    ];
    let mut arrived = script("Arrived", Vec::new(), vec![call("NO_OP", Vec::new())]);
    arrived.subroutine = true;
    let scripts = vec![
        script("Make", Vec::new(), make),
        script("Watch", named(&["Lone", "Wave", "Guard"]), Vec::new()),
        script("Hold", named(&["Lone", "Guard"]), Vec::new()),
        arrived,
    ];
    let players = [MapPlayerData {
        name: "The_Player".to_owned(),
        team: DeclaredName::new("player_1").unwrap(),
        plays: MapPlays::Person,
        picks: BTreeMap::new(),
    }];
    let sides = [side("The_Player", "FactionAmerica", scripts, Vec::new())];
    let objects = BTreeSet::new();
    let names = ScriptNames {
        units: &[],
        objects: &objects,
        box_value: BOX,
        music_fade_ms: FADE_MS,
        guard_chase_ms: CHASE_MS,
        shakes: GameDataIni::default().shakes,
        teams: &teams,
        templates: &templates,
        waypoints: &waypoints,
        areas: &[],
        borders: &[],
        types: &types,
        named_types: &BTreeMap::new(),
        delivers: &BTreeSet::from(["Plane".to_owned()]),
        rules: &RulesNames::default(),
        stage: &SceneStage::default(),
        ai: None,
    };
    let converted = MapScripts::of_sides(&sides, &players, names).unwrap();
    assert_eq!(converted.no_type, BTreeSet::from(["Ghost".to_owned()]));
    assert_eq!(converted.delivers, BTreeSet::from(["Plane".to_owned()]));
    let file = converted.file.unwrap();
    let in_order: Vec<&str> = file.teams.iter().map(|team| team.name.as_str()).collect();
    assert_eq!(
        in_order,
        ["Wave", "Guard", "teamThe_Player", "Drop", "Camp"]
    );
    assert_eq!(file.teams[4], teams[5]);
    assert_eq!(
        file.teams[0],
        TeamEntry {
            on_create: Some(ScriptPlaces {
                script: Some(3),
                group: None,
            }),
            members: vec![member(&humvee, 1, 2)],
            reinforcement: Some(TeamReinforcement {
                origin: Some(1),
                transport: Some(humvee.clone()),
                starts_full: false,
                transports_exit: true,
            }),
            ai: Some(TeamAi {
                priority: 5,
                rise: 2,
                fall: 1,
                recruitable: true,
                home: Some(0),
                idle_frames: Some(300),
                condition: Some(0),
                acts: true,
                most_instances: 3,
                reinforces: true,
            }),
            ..base("Wave")
        }
    );
    // Guard's conditions are of a script no list holds.
    let unbuilt = Some(TeamAi {
        priority: 0,
        rise: 0,
        fall: 0,
        recruitable: false,
        home: None,
        idle_frames: None,
        condition: None,
        acts: false,
        most_instances: 5,
        reinforces: false,
    });
    let delivered = Some(TeamReinforcement {
        origin: None,
        transport: None,
        starts_full: false,
        transports_exit: false,
    });
    assert_eq!(
        file.teams[1],
        TeamEntry {
            singleton: true,
            members: vec![member(&humvee, 0, 1)],
            reinforcement: delivered.clone(),
            ai: unbuilt.clone(),
            ..base("Guard")
        }
    );
    assert_eq!(
        file.teams[2],
        TeamEntry {
            kept: true,
            ai: unbuilt.clone(),
            ..base("teamThe_Player")
        }
    );
    assert_eq!(
        file.teams[3],
        TeamEntry {
            members: vec![member(&humvee, 0, 1)],
            reinforcement: delivered,
            ai: unbuilt,
            ..base("Drop")
        }
    );
    let condition_teams: Vec<Option<i64>> = file.scripts.iter().map(|script| script.team).collect();
    assert_eq!(condition_teams, [None, Some(0), Some(1), None]);
}

#[test]
fn areas_kinds_and_lists_of_types_take_their_places_and_the_entered_areas_are_watched() {
    // The map's areas are `Yard`, `OuterPerimeter1` and a second `Yard`, which no name reaches.
    // `Armor` is filled with `Tank` and `Ghost`, a template the original does not define, so it
    // holds one type, the first of every list's; `Crew`, in the order of the names the second, with
    // `Medic` and `Tank`, members 1 and 2.
    let areas = ["Yard", "OuterPerimeter1", "Yard"].map(str::to_owned);
    let named = ["Medic", "Tank"].map(|name| {
        let unit_type = DeclaredName::new(&name.to_ascii_lowercase()).unwrap();
        (name.to_owned(), unit_type)
    });
    let named_types = BTreeMap::from(named);
    let units = [unit(Some("Scout"))];
    let teams = [TeamEntry {
        name: "Convoy".to_owned(),
        team: DeclaredName::new("player_1").unwrap(),
        player: Some(0),
        units: Vec::new(),
        singleton: true,
        kept: false,
        on_create: None,
        members: Vec::new(),
        reinforcement: None,
        ai: None,
        stance: None,
    }];
    let area = |name| param(ParamType::TriggerArea, 0, name);
    let of_type = |name| param(ParamType::ObjectType, 0, name);
    let of_kind = |name| param(ParamType::KindOfParam, 0, name);
    let this = || param(ParamType::Side, 0, "<This Player>");
    let team = || param(ParamType::Team, 0, "Convoy");
    let at_least = |count| {
        [
            param(ParamType::Comparison, 3, ""),
            param(ParamType::Int, count, ""),
        ]
    };
    let has = |kind: &str, what: ScriptParam, place: &'static str| {
        let [comparison, count] = at_least(2);
        call(kind, vec![this(), comparison, count, what, area(place)])
    };
    let of_types = "PLAYER_HAS_COMPARISON_UNIT_TYPE_IN_TRIGGER_AREA";
    let of_kinds = "PLAYER_HAS_COMPARISON_UNIT_KIND_IN_TRIGGER_AREA";
    let conditions = vec![
        has(of_types, of_type("Tank"), "Yard"),
        has(of_types, of_type("Crew"), "Nowhere"),
        has(of_types, of_type("Ghost"), "Yard"),
        has(
            of_kinds,
            of_kind("SELECTABLE"),
            "[Skirmish]MyOuterPerimeter",
        ),
        has(
            of_kinds,
            of_kind("NO_SUCH_KIND"),
            "[Skirmish]MyInnerPerimeter",
        ),
        call(
            "TEAM_ENTERED_AREA_PARTIALLY",
            vec![
                team(),
                area("OuterPerimeter1"),
                param(ParamType::SurfacesAllowed, 3, ""),
            ],
        ),
        call(
            "NAMED_INSIDE_AREA",
            vec![param(ParamType::Unit, 0, "Scout"), area("Yard")],
        ),
    ];
    let listed = |kind: &str, list, name| {
        call(
            kind,
            vec![param(ParamType::ObjectTypeList, 0, list), of_type(name)],
        )
    };
    let actions = vec![
        listed("OBJECTLIST_ADDOBJECTTYPE", "Crew", "Tank"),
        listed("OBJECTLIST_ADDOBJECTTYPE", "Armor", "Ghost"),
        listed("OBJECTLIST_ADDOBJECTTYPE", "Armor", "Tank"),
        listed("OBJECTLIST_REMOVEOBJECTTYPE", "Crew", "Medic"),
        call("TEAM_GUARD_AREA", vec![team(), area("Yard")]),
    ];
    let players = [MapPlayerData {
        name: "The_Player".to_owned(),
        team: DeclaredName::new("player_1").unwrap(),
        plays: MapPlays::Person,
        picks: BTreeMap::new(),
    }];
    let sides = [side(
        "The_Player",
        "FactionAmerica",
        vec![script("Watch", vec![conditions], actions)],
        Vec::new(),
    )];
    assert_eq!(MapScripts::object_types(&sides, true), BTreeSet::new());
    assert_eq!(
        MapScripts::object_types(&sides, false),
        BTreeSet::from(["Crew", "Ghost", "Medic", "Tank"])
    );
    let names = ScriptNames {
        units: &units,
        objects: &BTreeSet::new(),
        box_value: BOX,
        music_fade_ms: FADE_MS,
        guard_chase_ms: CHASE_MS,
        shakes: GameDataIni::default().shakes,
        teams: &teams,
        templates: &[],
        waypoints: &[],
        areas: &areas,
        borders: &[],
        types: &BTreeMap::new(),
        named_types: &named_types,
        delivers: &BTreeSet::new(),
        rules: &RulesNames::default(),
        stage: &SceneStage::default(),
        ai: None,
    };
    let converted = MapScripts::of_sides(&sides, &players, names).unwrap();
    assert_eq!(converted.not_run, BTreeSet::new());
    assert_eq!(converted.no_type, BTreeSet::new());
    // Who came into `OuterPerimeter1` is asked, and of `Yard` who stands in it alone.
    assert_eq!(converted.watched, BTreeSet::from([1]));
    let file = converted.file.unwrap();
    let entry = |start, types: &[&str]| TypeListEntry {
        start,
        types: types
            .iter()
            .map(|name| DeclaredName::new(name).unwrap())
            .collect(),
    };
    assert_eq!(
        file.lists,
        [entry(0, &["tank"]), entry(1, &["medic", "tank"])]
    );
    let lost = |name: &str| {
        MapParam::Lost(LostName {
            lost: name.to_owned(),
        })
    };
    let in_area = |area| MapParam::Area(AreaPlace { area });
    let tank = MapParam::Type(TypeName {
        unit_type: DeclaredName::new("tank").unwrap(),
    });
    let selectable = MapParam::Tag(TagName {
        tag: DeclaredName::new("selectable").unwrap(),
    });
    let params = |calls: &[CallEntry]| -> Vec<Vec<MapParam>> {
        calls.iter().map(|call| call.params.clone()).collect()
    };
    let conditions = params(&file.scripts[0].conditions[0]);
    let what: Vec<&[MapParam]> = conditions[..5].iter().map(|params| &params[3..]).collect();
    assert_eq!(
        what,
        [
            &[tank, in_area(0)][..],
            &[MapParam::List(TypeListPlace { list: 1 }), lost("Nowhere")],
            &[lost("Ghost"), in_area(0)],
            &[selectable, in_area(1)],
            &[lost("NO_SUCH_KIND"), lost("[Skirmish]MyInnerPerimeter")],
        ]
    );
    let of_team = || MapParam::Team(TeamPlace { team: 0 });
    let scout = MapParam::Unit(UnitPlace {
        name: 0,
        unit: Some(0),
    });
    let member = |member| MapParam::Member(MemberPlace { member });
    assert_eq!(conditions[5], [of_team(), in_area(1), MapParam::Int(3)]);
    assert_eq!(conditions[6], [scout, in_area(0)]);
    assert_eq!(
        params(&file.scripts[0].actions),
        [
            vec![member(2)],
            vec![lost("Armor")],
            vec![member(0)],
            vec![member(1)],
            vec![of_team(), in_area(0)],
        ]
    );
}

#[test]
fn a_script_s_camera_is_its_changes_and_a_persons_match_starts_over_its_place() {
    // Of the list's calls: a move to a waypoint, its look joined to it; a watch of the car; a move
    // to a waypoint the map lacks; and a look of no move before it but the watch, not run.
    let at = |name: &str| param(ParamType::Waypoint, 0, name);
    let times = |first: ScriptParam| {
        let mut params = vec![first, real(2.0)];
        params.extend([0.0; 3].map(real));
        params
    };
    let watched = vec![
        param(ParamType::Unit, 0, "Car"),
        real(1.0),
        real(0.5),
        real(0.0),
        real(0.0),
    ];
    let actions = vec![
        call("MOVE_CAMERA_TO", times(at("Gate"))),
        call("CAMERA_MOD_LOOK_TOWARD", vec![at("InitialCameraPosition")]),
        call("CAMERA_LOOK_TOWARD_OBJECT", watched),
        call("MOVE_CAMERA_TO", times(at("Gone"))),
        call("CAMERA_MOD_LOOK_TOWARD", vec![at("Gate")]),
    ];
    let scene = script("Scene", Vec::new(), actions);
    let sides = [side(
        "The_Player",
        "FactionAmerica",
        vec![scene],
        Vec::new(),
    )];
    let place = |name: &str, x: i64| StageWaypoint {
        name: name.to_owned(),
        at: [Num::int(x), Num::ZERO],
        next: None,
    };
    let waypoints = vec![place("InitialCameraPosition", 5), place("Gate", 7)];
    let stage = SceneStage::new(Ground::default(), waypoints, &GameDataIni::default());
    let objects = BTreeSet::new();
    let converted = |plays| {
        let players = [MapPlayerData {
            name: "The_Player".to_owned(),
            team: DeclaredName::new("player_1").unwrap(),
            plays,
            picks: BTreeMap::new(),
        }];
        let names = ScriptNames {
            units: &[],
            objects: &objects,
            box_value: BOX,
            music_fade_ms: FADE_MS,
            guard_chase_ms: CHASE_MS,
            shakes: GameDataIni::default().shakes,
            teams: &[],
            templates: &[],
            waypoints: &[],
            areas: &[],
            borders: &[],
            types: &BTreeMap::new(),
            named_types: &BTreeMap::new(),
            delivers: &BTreeSet::new(),
            rules: &RulesNames::default(),
            stage: &stage,
            ai: None,
        };
        MapScripts::of_sides(&sides, &players, names).unwrap()
    };
    let person = converted(MapPlays::Person);
    let file = person.file.unwrap();
    let start = CameraEntry {
        at: Some([Num::int(5), Num::ZERO]),
        ..CameraEntry::default()
    };
    assert_eq!(file.camera, Some(start));
    assert_eq!(converted(MapPlays::Nobody).file.unwrap().camera, None);
    let change = |entry| MapParam::Camera(Box::new(entry));
    let entry = |kind, params| CallEntry { kind, params };
    let moved = CameraEntry {
        at: Some([Num::int(7), Num::ZERO]),
        toward: Some([Num::int(5), Num::ZERO]),
        ms: 2000,
        ..CameraEntry::default()
    };
    let watch = CameraEntry {
        ms: 1000,
        hold_ms: 500,
        ..CameraEntry::default()
    };
    let car = MapParam::Unit(UnitPlace {
        name: 0,
        unit: None,
    });
    let gone = MapParam::Lost(LostName {
        lost: "Gone".to_owned(),
    });
    assert_eq!(
        file.scripts[0].actions,
        [
            entry(CallEntryKind::Camera, vec![change(moved)]),
            entry(
                entry_kind("camera_look_toward_object"),
                vec![car, change(watch)]
            ),
            entry(CallEntryKind::Camera, vec![gone]),
            entry(entry_kind("camera_mod_look_toward"), Vec::new()),
        ]
    );
    let not_run = BTreeSet::from(["camera_mod_look_toward".to_owned()]);
    assert_eq!(person.not_run, not_run);
}

#[test]
fn reveals_take_their_players_and_places_and_borders_their_corners() {
    // Reveals for The_Player, the person, by its name, as `<Local Player>` and by names of none;
    // for Enemy, by its own; of a radius below 0, refused. The undo of `Base` takes its reveal's
    // place, radius and player; that of `None` is lost. Border 1 is of no size, and 2 is none.
    let side_of = |name: &str| param(ParamType::Side, 0, name);
    let at = |name: &str| param(ParamType::Waypoint, 0, name);
    let named = |name: &str| param(ParamType::RevealName, 0, name);
    let border = |at| {
        call(
            "MAP_SWITCH_BORDER",
            vec![param(ParamType::Boundary, at, "")],
        )
    };
    let reveal = |name: &str| {
        let place = vec![at("Gate"), real(50.0), side_of("Enemy"), named(name)];
        call("MAP_REVEAL_PERMANENTLY_AT_WAYPOINT", place)
    };
    let undo = |name: &str| call("MAP_UNDO_REVEAL_PERMANENTLY_AT_WAYPOINT", vec![named(name)]);
    let actions = vec![
        call("MAP_REVEAL_ALL", vec![side_of("The_Player")]),
        call("MAP_REVEAL_ALL_PERM", vec![side_of("<Local Player>")]),
        call("MAP_SHROUD_ALL", vec![side_of("Nobody")]),
        call(
            "MAP_SHROUD_AT_WAYPOINT",
            vec![at("Gate"), real(20.0), side_of("")],
        ),
        undo("Base"),
        reveal("Base"),
        undo("None"),
        border(0),
        border(1),
        border(2),
        call("DISABLE_BORDER_SHROUD", Vec::new()),
        call("PLAYER_ALL_DESTROYED", vec![side_of("Nobody")]),
    ];
    let player = |name: &str, team: &str, plays| MapPlayerData {
        name: name.to_owned(),
        team: DeclaredName::new(team).unwrap(),
        plays,
        picks: BTreeMap::new(),
    };
    let players = [
        player("Enemy", "player_1", MapPlays::Nobody),
        player("The_Player", "player_2", MapPlays::Person),
    ];
    let converted = |actions: Vec<MapScriptCall>| {
        let sides = [
            side("Enemy", "FactionGLA", Vec::new(), Vec::new()),
            side(
                "The_Player",
                "FactionAmerica",
                vec![script("Reveals", Vec::new(), actions)],
                Vec::new(),
            ),
        ];
        let area = Bounds::new([Num::ZERO, Num::int(-20)], [Num::int(30), Num::ZERO]);
        let names = ScriptNames {
            units: &[],
            objects: &BTreeSet::new(),
            box_value: BOX,
            music_fade_ms: FADE_MS,
            guard_chase_ms: CHASE_MS,
            shakes: GameDataIni::default().shakes,
            teams: &[],
            templates: &[],
            waypoints: &["Gate".to_owned()],
            areas: &[],
            borders: &[area, None],
            types: &BTreeMap::new(),
            named_types: &BTreeMap::new(),
            delivers: &BTreeSet::new(),
            rules: &RulesNames::default(),
            stage: &SceneStage::default(),
            ai: None,
        };
        MapScripts::of_sides(&sides, &players, names)
    };
    let file = converted(actions).unwrap().file.unwrap();
    let of = |player| MapParam::Player(PlayerPlace { player });
    let gate = || MapParam::Waypoint(WaypointPlace { waypoint: 0 });
    let meters = |radius| MapParam::Decimal(Num::int(radius));
    let lost = |name: &str| {
        MapParam::Lost(LostName {
            lost: name.to_owned(),
        })
    };
    let corners = MapParam::Border(BorderParam {
        corners: [[Num::ZERO, Num::int(-20)], [Num::int(30), Num::ZERO]],
    });
    let base = || vec![gate(), meters(50), of(0)];
    let params: Vec<_> = (file.scripts[0].actions.iter())
        .map(|call| call.params.clone())
        .collect();
    assert_eq!(
        params,
        [
            vec![of(1)],
            vec![of(1)],
            vec![of(1)],
            vec![gate(), meters(20), of(1)],
            base(),
            base(),
            vec![lost("None")],
            vec![corners],
            vec![lost("1")],
            vec![lost("2")],
            Vec::new(),
            vec![lost("Nobody")],
        ]
    );
    let undone = &file.scripts[0].actions[4];
    assert_eq!(
        undone.kind.name(),
        "map_undo_reveal_permanently_at_waypoint"
    );
    let below = vec![at("Gate"), real(-1.0), side_of("Enemy")];
    let refused = converted(vec![call("MAP_REVEAL_AT_WAYPOINT", below)]);
    assert_eq!(refused, Err(MapError::ScriptParam("Reveals".to_owned())));
}

#[test]
fn a_script_of_the_flags_counters_and_timers_alone_sleeps() {
    let call = |kind: &str, params: Vec<MapParam>| CallEntry {
        kind: entry_kind(kind),
        params,
    };
    let flag = call("flag", vec![MapParam::Int(0), MapParam::Bool(true)]);
    let less = MapParam::Operator("<");
    let counter = call("counter", vec![MapParam::Int(1), less, MapParam::Int(3)]);
    let expired = call("timer_expired", vec![MapParam::Int(0)]);
    let unit = MapParam::Unit(UnitPlace {
        name: 0,
        unit: Some(0),
    });
    let world = call("named_not_destroyed", vec![unit]);
    let entry = |conditions: Vec<Vec<CallEntry>>| ScriptEntry {
        name: String::new(),
        group: None,
        active: true,
        one_shot: false,
        subroutine: false,
        levels: [true; 3],
        delay_frames: 0,
        conditions,
        actions: Vec::new(),
        actions_false: Vec::new(),
        team: None,
        sleeps: false,
    };
    let state = || vec![vec![flag.clone()], vec![counter.clone(), expired.clone()]];
    // Of the state alone, of two lists, and of none, which never holds.
    assert!(entry(state()).may_sleep());
    assert!(entry(Vec::new()).may_sleep());
    // A condition of the world; a subroutine, one evaluated each 30 frames, one that runs
    // actions when it does not hold, and one of a condition team.
    assert!(!entry(vec![vec![flag.clone(), world]]).may_sleep());
    let changed: [fn(&mut ScriptEntry); 4] = [
        |script| script.subroutine = true,
        |script| script.delay_frames = 30,
        |script| {
            let none = CallEntry {
                kind: entry_kind("no_op"),
                params: Vec::new(),
            };
            script.actions_false = vec![none];
        },
        |script| script.team = Some(0),
    ];
    for change in changed {
        let mut script = entry(state());
        change(&mut script);
        assert!(!script.may_sleep(), "{script:?}");
    }
}
