use campfire_math::Num;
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
    let mut slow = script(
        "Slow",
        Vec::new(),
        vec![call("CAMERA_FADE_ADD", Vec::new())],
    );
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
            kind: "camera_fade_add".to_owned(),
            params: Vec::new(),
        }]
    );
    let lost = |name: &str| {
        MapParam::Lost(LostUnit {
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
        BTreeSet::from(["camera_fade_add".to_owned()])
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
fn a_run_kinds_parameter_of_another_type_is_refused() {
    let objects = BTreeSet::new();
    let names = ScriptNames {
        units: &[],
        objects: &objects,
        box_value: BOX,
    };
    let damage = call(
        "NAMED_DAMAGE",
        vec![
            param(ParamType::Unit, 0, "Wall"),
            param(ParamType::Real, 0, ""),
        ],
    );
    let sides = [side(
        "PlyrCivilian",
        "FactionCivilian",
        vec![script("Hurt", Vec::new(), vec![damage])],
        Vec::new(),
    )];
    let refused = MapScripts::convert(&sides, names).unwrap_err();
    assert!(
        matches!(&refused, MapError::ScriptParam(script) if script == "Hurt"),
        "{refused:?}"
    );
}
