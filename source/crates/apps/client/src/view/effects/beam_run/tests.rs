use super::*;

/// A beam of the first group, of a red strip 2 m wide inside a green one 4 m wide, its texture 3
/// times along it, scrolled a quarter a second, drawn for 5 s.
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
        tiles: 3.0,
        scroll: 0.25,
        time: Duration::from_secs(5),
    }
}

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

/// The view from 10 m over the origin at `seconds`.
fn view(seconds: u64) -> BeamView {
    BeamView {
        eye: Vec3::new(0.0, 10.0, 0.0),
        now: Duration::from_secs(seconds),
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
        play: 0,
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
        play: 0,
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
        play: 0,
    };
    for seconds in 0..=1024 {
        run.add(beam(seconds));
    }
    // The 1025th beam pushed out the first.
    assert_eq!(run.beams.len(), BeamRun::BEAMS);
    assert_eq!(run.beams.front(), Some(&beam(1)));
    assert_eq!(run.beams.back(), Some(&beam(1024)));
}
