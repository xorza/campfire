use super::*;
use crate::view::effects::effect_plays::TilesPlay;

/// A beam of the first group, of a red strip 2 m wide inside a green one 4 m wide, its texture 3
/// times along it, scrolled a quarter a second.
fn play() -> BeamPlay {
    BeamPlay {
        group: 0,
        layers: [
            BeamLayerPlay {
                width: 2.0,
                color: [1.0, 0.0, 0.0],
            },
            BeamLayerPlay {
                width: 4.0,
                color: [0.0, 0.5, 0.0],
            },
        ]
        .into(),
        tiles: TilesPlay::Along(3.0),
        scroll: 0.25,
    }
}

/// A shot's beam of the first strips, drawn for 5 s.
const SHOT: ShotBeamPlay = ShotBeamPlay {
    strips: 0,
    time: Duration::from_secs(5),
};

fn root(raw: u32) -> Entity {
    Entity::from_raw_u32(raw).unwrap()
}

/// The place of each root of `placed`, none for another, each `x` metres along `x`.
fn places(placed: &[(u32, f32)]) -> impl Fn(Entity) -> Option<Vec3> + '_ {
    |entity| {
        let found = placed.iter().find(|&&(raw, _)| root(raw) == entity);
        found.map(|&(_, x)| Vec3::new(x, 0.0, 0.0))
    }
}

/// The view from 10 m over the origin at `seconds`, of a texture twice as wide as high.
fn view(seconds: u64) -> BeamView<'static> {
    BeamView {
        eye: Vec3::new(0.0, 10.0, 0.0),
        now: Duration::from_secs(seconds),
        aspects: &[2.0],
    }
}

#[test]
fn a_beam_draws_each_layer_from_its_barrel_to_its_target_and_follows_both_for_its_time() {
    let plays = [play()];
    let mut run = BeamRun::new(1);
    run.add(Beam {
        from: root(1),
        to: Some(root(2)),
        end: Vec3::ZERO,
        shot: Duration::from_secs(1),
        play: SHOT,
    });
    // From the barrel at the origin to the target 10 m along `x`, seen from 10 m over the
    // origin: at the start, (10, 0, 0) × (0, 10, 0) = (0, 0, 100), and at the end, (10, 0, 0) ×
    // (−10, 10, 0) = (0, 0, 100), so the side is (0, 0, 1) by half each width, 1 and 2. At 3 s,
    // 2 s after its shot, its texture scrolled 0.5: `v` 0.5 at its start and 3.5 at its end.
    run.build(&plays, view(3), places(&[(1, 0.0), (2, 10.0)]));
    let group = run.group_mut(0).clone();
    assert_eq!(
        group.positions,
        [
            [0.0, 0.0, -1.0],
            [0.0, 0.0, 1.0],
            [10.0, 0.0, -1.0],
            [10.0, 0.0, 1.0],
            [0.0, 0.0, -2.0],
            [0.0, 0.0, 2.0],
            [10.0, 0.0, -2.0],
            [10.0, 0.0, 2.0],
        ]
    );
    let uvs = [[0.0, 0.5], [1.0, 0.5], [0.0, 3.5], [1.0, 3.5]];
    assert_eq!(group.uvs, [uvs, uvs].concat());
    let [red, green] = [[1.0, 0.0, 0.0, 1.0], [0.0, 0.5, 0.0, 1.0]];
    assert_eq!(group.colors, [[red; 4], [green; 4]].concat());
    assert_eq!(group.indices, [0, 1, 2, 2, 1, 3, 4, 5, 6, 6, 5, 7]);

    // Its end follows its target to 20 m; once the target is gone, it holds where it last
    // stood, though its root comes back elsewhere, at 4 s, its scroll 0.75.
    run.build(&plays, view(3), places(&[(1, 0.0), (2, 20.0)]));
    assert_eq!(run.group_mut(0).positions[2], [20.0, 0.0, -1.0]);
    run.build(&plays, view(4), places(&[(1, 0.0)]));
    let group = run.group_mut(0).clone();
    assert_eq!(group.positions[2], [20.0, 0.0, -1.0]);
    assert_eq!(group.uvs[0], [0.0, 0.75]);
    run.build(&plays, view(4), places(&[(1, 0.0), (2, 30.0)]));
    assert_eq!(run.group_mut(0).positions[2], [20.0, 0.0, -1.0]);

    // It goes at 6 s, 5 s after its shot, and draws nothing.
    run.build(&plays, view(6), places(&[(1, 0.0)]));
    assert_eq!(run.group_mut(0).indices, Vec::<u32>::new());
    assert!(run.beams.is_empty());

    // A beam whose barrel is gone goes at once.
    run.add(Beam {
        from: root(3),
        to: None,
        end: Vec3::new(5.0, 0.0, 0.0),
        shot: Duration::from_secs(6),
        play: SHOT,
    });
    run.build(&plays, view(6), places(&[(3, 0.0)]));
    assert_eq!(run.group_mut(0).indices.len(), 12);
    run.build(&plays, view(7), places(&[]));
    assert!(run.beams.is_empty());
}

#[test]
fn a_run_holds_its_newest_beams_alone() {
    let mut run = BeamRun::new(1);
    let beam = |seconds| Beam {
        from: root(1),
        to: None,
        end: Vec3::ZERO,
        shot: Duration::from_secs(seconds),
        play: SHOT,
    };
    for seconds in 0..=1024 {
        run.add(beam(seconds));
    }
    // The 1025th beam pushed out the first.
    assert_eq!(run.beams.len(), BeamRun::BEAMS);
    assert_eq!(run.beams.front(), Some(&beam(1)));
    assert_eq!(run.beams.back(), Some(&beam(1024)));
}

#[test]
fn a_unit_s_beam_stands_for_its_frame_scaled_across_and_tiled_by_its_width() {
    // From 20 m over the origin down to it, seen from (0, 10, 10): at the top,
    // (0, −20, 0) × (0, −10, 10) = (−200, 0, 0), and at the bottom, (0, −20, 0) × (0, 10, 10) =
    // (−200, 0, 0), so the side is (−1, 0, 0) by half each width, scaled by 0.5: 0.5 and 1. Tiled
    // by its width times 0.25, a 20 m strip 1 m wide of a texture twice as wide as high repeats it
    // 20 / 1 × 2 × 0.25 = 10 times, and one 2 m wide 5 times, scrolled 0.25 × 3 s = 0.75 since its
    // start. A shot's beam draws beside it, and a frame's standing beams go with it.
    let plays = [BeamPlay {
        tiles: TilesPlay::ByWidth(0.25),
        ..play()
    }];
    let mut run = BeamRun::new(1);
    run.standing_mut().push(StandingBeam {
        strips: 0,
        top: Vec3::new(0.0, 20.0, 0.0),
        bottom: Vec3::ZERO,
        scale: 0.5,
        since: Duration::from_secs(3),
    });
    let view = BeamView {
        eye: Vec3::new(0.0, 10.0, 10.0),
        ..view(3)
    };
    run.build(&plays, view, places(&[]));
    let group = run.group_mut(0).clone();
    assert_eq!(
        group.positions,
        [
            [0.5, 20.0, 0.0],
            [-0.5, 20.0, 0.0],
            [0.5, 0.0, 0.0],
            [-0.5, 0.0, 0.0],
            [1.0, 20.0, 0.0],
            [-1.0, 20.0, 0.0],
            [1.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0],
        ]
    );
    let vs: Vec<f32> = group.uvs.iter().map(|&[_, v]| v).collect();
    assert_eq!(vs, [0.75, 0.75, 10.75, 10.75, 0.75, 0.75, 5.75, 5.75]);
    run.add(Beam {
        from: root(1),
        to: None,
        end: Vec3::new(10.0, 0.0, 0.0),
        shot: Duration::from_secs(3),
        play: SHOT,
    });
    run.build(&plays, view, places(&[(1, 0.0)]));
    assert_eq!(run.group_mut(0).indices.len(), 12);
}

#[test]
fn a_strip_repeats_its_texture_along_it_or_by_its_width() {
    // Along: its count whatever its shape. By its width: 30 m over 1.5 m, times an aspect of 2
    // and a scalar of 0.5, 20 times; at twice the width, half that; of no width, none.
    assert_eq!(TilesPlay::Along(3.0).along(30.0, 1.5, 2.0), 3.0);
    assert_eq!(TilesPlay::ByWidth(0.5).along(30.0, 1.5, 2.0), 20.0);
    assert_eq!(TilesPlay::ByWidth(0.5).along(30.0, 3.0, 2.0), 10.0);
    assert_eq!(TilesPlay::ByWidth(0.5).along(30.0, 0.0, 2.0), 0.0);
}
