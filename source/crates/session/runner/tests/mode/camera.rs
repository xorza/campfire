use campfire_common::Tick;
use campfire_script::CapabilityRefusal;

use super::*;

#[test]
fn a_mode_moves_the_camera_and_one_change_it_cannot_make_fails() {
    // The test mode runs 10 ticks a second, so a tick is 100 ms.
    let script = r#"
fn take_input(ctx, player, name, value) {
    if value == "go" {
        ctx.move_camera(#{
            at: vector(1, 0, 2),
            toward: vector(3, 0, 4),
            height: 30,
            tilt: num(1) / 2,
            ms: 450,
            ease_in_ms: 50,
            ease_out_ms: 150,
        });
        ctx.move_camera(#{ at: 7, yaw: 90 });
        ctx.move_camera(#{ turn: -90, ms: 100 });
        ctx.move_camera(#{ toward: 7, ms: 100, hold_ms: 250 });
        ctx.stop_camera();
    } else if value == "nothing" {
        ctx.move_camera(#{ ms: 100 });
    } else if value == "two" {
        ctx.move_camera(#{ yaw: 1, turn: 1 });
    } else if value == "held" {
        ctx.move_camera(#{ toward: vector(1, 0, 2), hold_ms: 100 });
    } else if value == "eased" {
        ctx.move_camera(#{ tilt: 1, ms: 100, ease_in_ms: 60, ease_out_ms: 60 });
    } else if value == "nobody" {
        ctx.move_camera(#{ at: -1 });
    } else if value == "odd" {
        ctx.move_camera(#{ roll: 1 });
    }
}
"#;
    let tree = mode_packages(&format!("{script}{PICKING}"));
    let mut game = started(&tree, ScriptLimits::ROOMY).unwrap();
    let entity = game.match_entity().unwrap();
    // The match holds no camera until its scripts first move it.
    assert_eq!(game.get::<MatchCamera>(entity), None);
    Mode::tick_inputs(&mut game, &[(0, input("probe", "go"))]);
    let tick = Tick::new(game.resource::<SimTick>().start().get() - 1);
    let point = |x, z| CameraSpot::Point(Vec3::new(Num::int(x), Num::ZERO, Num::int(z)));
    let unit = CameraSpot::Unit(StableId::from_int(7).unwrap());
    let none = CameraChange {
        place: None,
        facing: None,
        height: None,
        tilt: None,
        span: CameraSpan {
            lasts: Ticks::ZERO,
            ease_in: Ticks::ZERO,
            ease_out: Ticks::ZERO,
        },
    };
    let over = |lasts, ease_in, ease_out| {
        let [lasts, ease_in, ease_out] = [lasts, ease_in, ease_out].map(Ticks::new);
        CameraSpan {
            lasts,
            ease_in,
            ease_out,
        }
    };
    let camera = game.get::<MatchCamera>(entity).unwrap();
    let given: Vec<_> = (camera.log().since(0))
        .map(|given| (given.tick, given.value))
        .collect();
    // 450 ms are 5 ticks, 150 are 2, and 50 are 1; 250 are 3.
    let changes = [
        CameraChange {
            place: Some(CameraPlace::Spot(point(1, 2))),
            facing: Some(CameraFacing::Toward {
                spot: point(3, 4),
                hold: Ticks::ZERO,
            }),
            height: Some(Num::int(30)),
            tilt: Some(Num::HALF),
            span: over(5, 1, 2),
        },
        CameraChange {
            place: Some(CameraPlace::Spot(unit)),
            facing: Some(CameraFacing::Yaw(Num::int(90))),
            ..none
        },
        CameraChange {
            facing: Some(CameraFacing::Turn(Num::int(-90))),
            span: over(1, 0, 0),
            ..none
        },
        CameraChange {
            facing: Some(CameraFacing::Toward {
                spot: unit,
                hold: Ticks::new(3),
            }),
            span: over(1, 0, 0),
            ..none
        },
        CameraChange::STAND,
    ];
    assert_eq!(given, changes.map(|change| (tick, change)));
    // A change of nothing, two turns, a point held in view, eases longer than their change, a unit
    // of no id, and a part there is none of fail, and change nothing.
    let probes = ["nothing", "two", "held", "eased", "nobody", "odd"];
    Mode::tick_inputs(&mut game, &probes.map(|value| (0, input("probe", value))));
    let refused = probes.map(|_| FailureKind::Api(ModeRefusal::NotACamera.refused()));
    assert_eq!(Mode::failures(&mut game), refused);
    assert_eq!(game.get::<MatchCamera>(entity).unwrap().log().given(), 5);
}

#[test]
fn a_mode_sets_the_stage_and_one_change_it_cannot_make_fails() {
    // The test mode runs 10 ticks a second, so 450 ms are 5 ticks.
    let script = r#"
fn take_input(ctx, player, name, value) {
    if value == "start" {
        ctx.set_stage(#{ letterbox: true, input: false, marks: false, sky: false, border: true, ms: 450 });
    } else if value == "gray" {
        ctx.set_stage(#{ letterbox: true, gray: true, marks: true });
    } else if value == "end" {
        ctx.set_stage(#{ letterbox: false, gray: false, input: true, sky: true, border: false, ms: 100 });
    } else if value == "nothing" {
        ctx.set_stage(#{ ms: 100 });
    } else if value == "slow" {
        ctx.set_stage(#{ input: false, ms: 100 });
    } else if value == "odd" {
        ctx.set_stage(#{ curtain: true });
    } else if value == "hidden" {
        ctx.set_stage(#{ minimap: false });
    } else if value == "forced" {
        ctx.set_stage(#{ minimap_forced: true });
    } else if value == "normal" {
        ctx.set_stage(#{ minimap: true, minimap_forced: false });
    } else if value == "dry" {
        ctx.set_stage(#{ weather: false });
    } else if value == "wet" {
        ctx.set_stage(#{ weather: true });
    } else if value == "wrecks" {
        ctx.set_wreck_times(0, 1000);
    } else if value == "unsunk" {
        ctx.set_wreck_times(0, -1);
    } else if value == "unstaying" {
        ctx.set_wreck_times(-1, 1000);
    } else if value == "own wrecks" {
        ctx.reset_wreck_times();
    }
}
"#;
    let tree = mode_packages(&format!("{script}{PICKING}"));
    let mut game = started(&tree, ScriptLimits::ROOMY).unwrap();
    let entity = game.match_entity().unwrap();
    assert_eq!(game.get::<MatchStage>(entity), None);
    let after = |game: &mut World, value| {
        Mode::tick_inputs(game, &[(0, input("probe", value))]);
        *game.get::<MatchStage>(entity).unwrap()
    };
    let fade = |on, lasts| StageFade {
        on,
        lasts: Ticks::new(lasts),
    };
    let start = MatchStage {
        letterbox: fade(true, 5),
        gray: fade(false, 0),
        input_held: true,
        marks_hidden: true,
        sky_hidden: true,
        border_lit: true,
        minimap_forced: false,
        minimap_hidden: false,
        weather_hidden: false,
        wrecks: None,
    };
    assert_eq!(after(&mut game, "start"), start);
    // The minimap shows as its player's radar does, at the start.
    assert!(start.shows_minimap(true));
    assert!(!start.shows_minimap(false));
    // A part a change leaves out stays, and one already there keeps the time it came over.
    let gray = MatchStage {
        gray: fade(true, 0),
        marks_hidden: false,
        ..start
    };
    assert_eq!(after(&mut game, "gray"), gray);
    let end = MatchStage {
        letterbox: fade(false, 1),
        gray: fade(false, 1),
        input_held: false,
        marks_hidden: false,
        sky_hidden: false,
        border_lit: false,
        minimap_forced: false,
        minimap_hidden: false,
        weather_hidden: false,
        wrecks: None,
    };
    assert_eq!(after(&mut game, "end"), end);
    // Hidden, it shows neither with a radar nor without; forced, with either, the hide held; back
    // to normal, by the radar again.
    let hidden = MatchStage {
        minimap_hidden: true,
        ..end
    };
    assert_eq!(after(&mut game, "hidden"), hidden);
    assert!(!hidden.shows_minimap(true));
    assert!(!hidden.shows_minimap(false));
    let forced = MatchStage {
        minimap_forced: true,
        ..hidden
    };
    assert_eq!(after(&mut game, "forced"), forced);
    assert!(forced.shows_minimap(true));
    assert!(forced.shows_minimap(false));
    assert_eq!(after(&mut game, "normal"), end);
    // The weather stops falling, and falls again.
    let dry = MatchStage {
        weather_hidden: true,
        ..end
    };
    assert_eq!(after(&mut game, "dry"), dry);
    assert_eq!(after(&mut game, "wet"), end);
    // The wrecks stay no time and sink a second, 10 ticks, the rest of the stage as it was, until
    // they keep their own again.
    let wrecks = MatchStage {
        wrecks: Some(WreckTimes {
            stay: Ticks::new(0),
            sink: Ticks::new(10),
        }),
        ..end
    };
    assert_eq!(after(&mut game, "wrecks"), wrecks);
    let timeless = ["unsunk", "unstaying"].map(|value| (0, input("probe", value)));
    Mode::tick_inputs(&mut game, &timeless);
    let refused = timeless.map(|_| FailureKind::Api(ModeRefusal::NegativeWreckTime.refused()));
    assert_eq!(Mode::failures(&mut game), refused);
    assert_eq!(game.get::<MatchStage>(entity), Some(&wrecks));
    assert_eq!(after(&mut game, "own wrecks"), end);
    // A change of nothing, a time of a part that does not fade, and a part there is none of fail,
    // and change nothing.
    let probes = ["nothing", "slow", "odd"];
    Mode::tick_inputs(&mut game, &probes.map(|value| (0, input("probe", value))));
    let refused = probes.map(|_| FailureKind::Api(ModeRefusal::NotAStage.refused()));
    assert_eq!(Mode::failures(&mut game), refused);
    assert_eq!(game.get::<MatchStage>(entity), Some(&end));
}

#[test]
fn a_mode_moves_the_play_area_within_the_maps_bounds() {
    let script = r#"
fn take_input(ctx, player, name, value) {
    if value == "part" {
        ctx.set_play_area(vector(4, 0, -3), vector(-2, 9, 5));
    } else if value == "line" {
        ctx.set_play_area(vector(4, 0, -3), vector(4, 0, 5));
    } else if value == "past" {
        ctx.set_play_area(vector(0, 0, 0), vector(16000, 0, 5));
    }
}
"#;
    let tree = mode_packages(&format!("{script}{PICKING}"));
    let mut game = started(&tree, ScriptLimits::ROOMY).unwrap();
    assert_eq!(PlayArea::of_match(&game), bounds());
    // Between two opposite corners, whichever they are, at any height.
    let corner = |x, z| [Num::int(x), Num::int(z)];
    let part = Bounds::new(corner(-2, -3), corner(4, 5)).unwrap();
    Mode::tick_inputs(&mut game, &[(0, input("probe", "part"))]);
    assert_eq!(PlayArea::of_match(&game), part);
    // A rectangle of no width, and one past the map's bounds, fail, and change nothing.
    let probes = ["line", "past"];
    Mode::tick_inputs(&mut game, &probes.map(|value| (0, input("probe", value))));
    let refused = probes.map(|_| FailureKind::Api(ModeRefusal::NotAPlayArea.refused()));
    assert_eq!(Mode::failures(&mut game), refused);
    assert_eq!(PlayArea::of_match(&game), part);
}
