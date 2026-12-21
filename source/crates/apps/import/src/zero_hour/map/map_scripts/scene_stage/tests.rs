use campfire_units::{CellSplit, HeightGrid};

use super::*;
use crate::zero_hour::format::map::map_script_list::script_kind::CallKind;

const fn real(real: f32) -> ScriptParam {
    ScriptParam::Value {
        kind: ParamType::Real,
        int: 0,
        real,
        text: String::new(),
    }
}

const fn share(real: f32) -> ScriptParam {
    ScriptParam::Value {
        kind: ParamType::Percent,
        int: 0,
        real,
        text: String::new(),
    }
}

fn at(name: &str) -> ScriptParam {
    ScriptParam::Value {
        kind: ParamType::Waypoint,
        int: 0,
        real: 0.0,
        text: name.to_owned(),
    }
}

fn call(kind: &str, params: Vec<ScriptParam>) -> MapScriptCall {
    MapScriptCall {
        kind: CallKind::named(kind),
        params,
    }
}

fn ground(x: i64, z: i64) -> [Num; 2] {
    [x, z].map(Num::int)
}

/// A stage of a ground 100 m wide and deep whose east edge is 50 m high and the rest 0, so the
/// game's camera starts over 0; its path from `From` to `To`, and `Loop` on to `From`.
fn stage() -> SceneStage {
    let grid = HeightGrid::new(
        ground(0, -100),
        Num::int(50),
        Num::int(1),
        3,
        vec![0, 0, 50, 0, 0, 50, 0, 0, 50],
    );
    let ground_of = Ground::new(grid.unwrap(), CellSplit::OneThree, None).unwrap();
    let waypoint = |name: &str, at, next| StageWaypoint {
        name: name.to_owned(),
        at,
        next,
    };
    let waypoints = vec![
        waypoint("From", ground(10, -50), Some(1)),
        waypoint("To", ground(60, -50), None),
        waypoint("Loop", ground(0, 0), Some(0)),
        waypoint("InitialCameraPosition", ground(40, -50), None),
    ];
    let mut data = GameDataIni::default();
    data.camera_height = 232.0;
    data.max_camera_height = 310.0;
    SceneStage::new(ground_of, waypoints, &data)
}

fn moved(entry: CameraEntry) -> SceneCall {
    SceneCall::Move(Box::new(entry))
}

#[test]
fn a_zoom_is_a_height_and_a_final_one_of_the_ground_around_its_place() {
    let stage = stage();
    assert_eq!(stage.start(), Some(ground(40, -50)));
    let calls = [
        call(
            "SETUP_CAMERA",
            vec![at("To"), real(0.5), real(0.25), at("From")],
        ),
        call(
            "ZOOM_CAMERA",
            vec![real(0.5), real(2.0), real(0.5), real(1.0)],
        ),
        call(
            "PITCH_CAMERA",
            vec![real(-0.5), real(0.0), real(0.0), real(0.0)],
        ),
        call(
            "RESET_CAMERA",
            vec![at("From"), real(1.0), real(0.0), real(0.0)],
        ),
    ];
    // 40 m from `To`, at x 60, lies the edge at 50 m: half of 50 + 310 is 180. A zoom of half
    // is half of 0 + 232, 116. 40 m east of `From`, at x 10, the ground is still 0.
    assert_eq!(
        stage.calls(&calls),
        [
            moved(CameraEntry {
                at: Some(ground(60, -50)),
                toward: Some(ground(10, -50)),
                height: Some(Num::int(180)),
                tilt: Some(Num::ONE / Num::int(4)),
                ..CameraEntry::default()
            }),
            moved(CameraEntry {
                height: Some(Num::int(116)),
                ms: 2000,
                ease_in_ms: 500,
                ease_out_ms: 1000,
                ..CameraEntry::default()
            }),
            moved(CameraEntry {
                tilt: Some(-Num::ONE / Num::int(2)),
                ..CameraEntry::default()
            }),
            moved(CameraEntry {
                at: Some(ground(10, -50)),
                yaw: Some(Num::ZERO),
                height: Some(Num::int(310)),
                tilt: Some(Num::ONE),
                ms: 1000,
                ..CameraEntry::default()
            }),
        ]
    );
}

#[test]
fn a_change_of_a_move_joins_the_move_before_it_in_its_script() {
    let stage = stage();
    let calls = [
        call("CAMERA_MOD_LOOK_TOWARD", vec![at("To")]),
        call(
            "MOVE_CAMERA_TO",
            vec![at("From"), real(4.0), real(0.1), real(3.0), real(2.0)],
        ),
        call("NO_OP", vec![]),
        call("CAMERA_MOD_FREEZE_ANGLE", vec![]),
        call("CAMERA_MOD_LOOK_TOWARD", vec![at("To")]),
        call(
            "CAMERA_MOD_SET_FINAL_PITCH",
            vec![real(0.5), share(0.25), share(0.0)],
        ),
        call(
            "CAMERA_MOD_SET_FINAL_ZOOM",
            vec![real(0.5), share(0.0), share(0.5)],
        ),
        call(
            "ROTATE_CAMERA",
            vec![real(0.25), real(20.0), real(0.0), real(0.0)],
        ),
        call("CAMERA_MOD_LOOK_TOWARD", vec![at("To")]),
        call(
            "CAMERA_MOD_SET_FINAL_PITCH",
            vec![real(1.0), share(0.0), share(0.0)],
        ),
        call(
            "CAMERA_MOD_SET_FINAL_ZOOM",
            vec![real(1.0), share(0.0), share(0.0)],
        ),
        call(
            "MOVE_CAMERA_TO",
            vec![at("Gone"), real(1.0), real(0.0), real(0.0), real(0.0)],
        ),
    ];
    assert_eq!(
        stage.calls(&calls),
        [
            SceneCall::Alone,
            // Its eases overlap by a second, which the first gives up.
            moved(CameraEntry {
                at: Some(ground(10, -50)),
                toward: Some(ground(60, -50)),
                ms: 4000,
                ease_in_ms: 2000,
                ease_out_ms: 2000,
                ..CameraEntry::default()
            }),
            SceneCall::Other,
            SceneCall::Folded,
            SceneCall::Folded,
            moved(CameraEntry {
                tilt: Some(Num::ONE / Num::int(2)),
                ms: 4000,
                ease_in_ms: 1000,
                ..CameraEntry::default()
            }),
            moved(CameraEntry {
                height: Some(Num::int(155)),
                ms: 4000,
                ease_out_ms: 2000,
                ..CameraEntry::default()
            }),
            moved(CameraEntry {
                turn: Some(Num::int(90)),
                ms: 20_000,
                ..CameraEntry::default()
            }),
            // A turn looks where it turns, and goes to no place whose ground a zoom counts from.
            SceneCall::Alone,
            moved(CameraEntry {
                tilt: Some(Num::ONE),
                ms: 20_000,
                ..CameraEntry::default()
            }),
            SceneCall::Alone,
            SceneCall::Lost("Gone".to_owned()),
        ]
    );
}

#[test]
fn a_path_of_one_leg_is_a_move_and_a_unit_is_watched_for_its_hold() {
    let stage = stage();
    let unit = ScriptParam::Value {
        kind: ParamType::Unit,
        int: 0,
        real: 0.0,
        text: "Car".to_owned(),
    };
    let times = || vec![real(8.0), real(0.0), real(0.0), real(6.0)];
    let path = |name: &str| {
        let params = [vec![at(name)], times()].concat();
        call("MOVE_CAMERA_ALONG_WAYPOINT_PATH", params)
    };
    let calls = [
        path("From"),
        path("Loop"),
        path("To"),
        call(
            "CAMERA_LOOK_TOWARD_OBJECT",
            vec![unit, real(1.0), real(3.0), real(0.0), real(0.0)],
        ),
        call(
            "CAMERA_MOD_SET_FINAL_PITCH",
            vec![real(0.5), share(0.0), share(0.0)],
        ),
        call(
            "CAMERA_LOOK_TOWARD_WAYPOINT",
            vec![at("To"), real(3.0), real(1.0), real(0.0), real(0.0)],
        ),
        call("CAMERA_MOTION_BLUR_JUMP", vec![at("To"), real(0.0)]),
    ];
    assert_eq!(
        stage.calls(&calls),
        [
            moved(CameraEntry {
                at: Some(ground(60, -50)),
                ms: 8000,
                ease_out_ms: 6000,
                ..CameraEntry::default()
            }),
            SceneCall::Alone,
            SceneCall::Alone,
            moved(CameraEntry {
                ms: 1000,
                hold_ms: 3000,
                ..CameraEntry::default()
            }),
            moved(CameraEntry {
                tilt: Some(Num::ONE / Num::int(2)),
                ms: 4000,
                ..CameraEntry::default()
            }),
            moved(CameraEntry {
                toward: Some(ground(60, -50)),
                ms: 3000,
                ease_in_ms: 1000,
                ..CameraEntry::default()
            }),
            moved(CameraEntry {
                at: Some(ground(60, -50)),
                ..CameraEntry::default()
            }),
        ]
    );
}
