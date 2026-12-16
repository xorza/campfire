use super::*;
use crate::zero_hour::install::samples::FixtureInstall;

/// A section of a quad from `x` to `x + length` along `x` and from −2 to 6 across, at `height`,
/// facing up, its coordinates `u` along it.
fn section(x: f32, length: f32, height: f32) -> BridgeSection {
    BridgeSection {
        positions: vec![
            Vec3::new(x, -2.0, height),
            Vec3::new(x + length, -2.0, height),
            Vec3::new(x, 6.0, height),
            Vec3::new(x + length, 6.0, height),
        ],
        normals: vec![Vec3::Z; 4],
        coordinates: vec![[0.0, 1.0], [1.0, 1.0], [0.0, 0.0], [1.0, 0.0]],
        triangles: vec![[0, 1, 2], [2, 1, 3]],
    }
}

/// The fixture's `Span.w3d` as its file lays it: a left section from −10 to 0 at height 1, a
/// span from 0 to 20 and a right section from 20 to 30.
fn spanned() -> BridgeModel {
    BridgeModel::of(
        section(-10.0, 10.0, 1.0),
        Some(section(0.0, 20.0, 0.0)),
        Some(section(20.0, 10.0, 0.0)),
    )
}

#[test]
fn a_model_s_sections_are_its_sub_objects_as_the_game_walks_them() {
    let FixtureInstall {
        test_dir: _dir,
        install,
    } = FixtureInstall::new();
    let mut assets = ModelAssets::new(&install);
    // Of either case: the left section is `BRIDGE_LEFT01`, moved by its pivot to −10 and up 1;
    // `BRIDGE_LEFT02`, after it, starts with `BRIDGE_LEFT` but not with `BRIDGE_LEFT01`, so it is
    // passed over. The coordinates are the game's, `V` as `1 − V`.
    let model = BridgeModel::load("Span", &mut assets).unwrap().unwrap();
    assert_eq!(model, spanned());
    assert_eq!(model.left_x, [-10.0, 0.0]);
    assert_eq!(model.span_x, [0.0, 20.0]);
    assert_eq!(model.right_x, [20.0, 30.0]);
    assert_eq!(model.sides, [-2.0, 6.0]);
    // The sections meet, so its span repeats.
    assert!(model.repeats);
    // A model no file holds, a render object that is no HLOD of a left section, and one of no
    // left section, as the tank's, lay no bridge.
    for name in ["Gone", "Rock01", "Tank"] {
        assert_eq!(
            BridgeModel::load(name, &mut assets).unwrap(),
            None,
            "{name}"
        );
    }
}

#[test]
fn a_span_repeats_where_the_sections_meet_within_a_twentieth_of_the_length() {
    // The model is 40 long, so the sections may overlap by 2.
    let of = |span: BridgeSection, right: BridgeSection| {
        BridgeModel::of(section(-10.0, 10.0, 1.0), Some(span), Some(right)).repeats
    };
    assert!(of(section(-2.0, 22.0, 0.0), section(18.0, 12.0, 0.0)));
    assert!(!of(section(-2.5, 22.5, 0.0), section(20.0, 10.0, 0.0)));
    assert!(!of(section(0.0, 20.0, 0.0), section(17.5, 12.5, 0.0)));
    // A span between ends that meet has no length to repeat.
    assert!(!of(section(0.0, 1.0, 0.0), section(0.0, 30.0, 0.0)));
    // A model of no span or of no right section is fixed: its span and its right end where its
    // left section does.
    let fixed = BridgeModel::of(
        section(-10.0, 10.0, 1.0),
        Some(section(0.0, 20.0, 0.0)),
        None,
    );
    assert!(!fixed.repeats);
    assert_eq!(fixed.span_x, [0.0; 2]);
    assert_eq!(fixed.right_x, [0.0; 2]);
}

#[test]
fn a_deck_lies_between_the_model_s_sides_its_scale_wide() {
    // Sides at −2 and 6 across, of scale 0.5: 4 wide, its middle 1 to the left of the line from
    // its start to its end, which runs along `x`, so `y` + 1.
    let model = spanned();
    let ends = BridgeEnds {
        from: Vec3::new(0.0, 0.0, 0.25),
        to: Vec3::new(100.0, 0.0, 0.5),
        scale: 0.5,
    };
    assert_eq!(
        model.deck(ends),
        BridgeDeck {
            from: Vec3::new(0.0, 1.0, 0.25),
            to: Vec3::new(100.0, 1.0, 0.5),
            width: 4.0,
        }
    );
    // Along `y`, the left is `−x`.
    let along_y = BridgeEnds {
        to: Vec3::new(0.0, 100.0, 0.25),
        ..ends
    };
    assert_eq!(model.deck(along_y).from, Vec3::new(-1.0, 0.0, 0.25));
}

#[test]
fn a_bridge_lays_its_left_end_as_many_spans_as_fill_it_and_its_right_end() {
    let model = spanned();
    let mut laid = LaidSections::default();
    // 100 long of a model 40 long whose span is 20: (100 − 20 + 10) / 20 = 4.5, so 4 spans, and
    // the bridge 40 + 3 · 20 = 100 long, so `x` is not stretched. The left section's least `x`,
    // −10, lies at the start; each axis across and up is scaled by 0.5.
    let ends = BridgeEnds {
        from: Vec3::new(5.0, 7.0, 1.0),
        to: Vec3::new(105.0, 7.0, 1.0),
        scale: 0.5,
    };
    model.lay(ends, &mut laid);
    assert_eq!(laid.positions.len(), 4 + 4 * 4 + 4);
    // Each section's least `x`, its first vertex's, and its greatest, its last's.
    let lows: Vec<f32> = laid.positions.chunks(4).map(|quad| quad[0].x).collect();
    assert_eq!(lows, [5.0, 15.0, 35.0, 55.0, 75.0, 95.0]);
    let highs: Vec<f32> = laid.positions.chunks(4).map(|quad| quad[3].x).collect();
    assert_eq!(highs, [15.0, 35.0, 55.0, 75.0, 95.0, 105.0]);
    // Across from −1 to 3, up 0.5 for the left section's height of 1, 0 for the others.
    assert_eq!(laid.positions[0], Vec3::new(5.0, 6.0, 1.5));
    assert_eq!(laid.positions[3], Vec3::new(15.0, 10.0, 1.5));
    assert_eq!(laid.positions[4], Vec3::new(15.0, 6.0, 1.0));
    assert!(laid.normals.iter().all(|&normal| normal == Vec3::Z));
    assert_eq!(laid.coordinates.len(), laid.positions.len());
    // Each section's triangles follow on its own vertices.
    assert_eq!(laid.triangles.len(), 12);
    assert_eq!(laid.triangles[2], [4, 5, 6]);
    assert_eq!(laid.triangles[11], [22, 21, 23]);

    // 70 long: (70 − 20 + 10) / 20 = 3, the bridge 80 long, its `x` 7/8 of the model's.
    let mut laid = LaidSections::default();
    let ends = BridgeEnds {
        from: Vec3::ZERO,
        to: Vec3::new(70.0, 0.0, 0.0),
        scale: 1.0,
    };
    model.lay(ends, &mut laid);
    assert_eq!(laid.positions.len(), 4 + 3 * 4 + 4);
    assert_eq!(laid.positions.last().unwrap().x, 70.0);
    assert_eq!(laid.positions[1].x, 8.75);
    // Shorter than its two ends, at (20 − 20 + 10) / 20 = 0.5, it lays no span, and the bridge
    // 40 − 20 = 20 long: its right end moves back a span, over its left.
    let mut laid = LaidSections::default();
    let ends = BridgeEnds {
        to: Vec3::new(20.0, 0.0, 0.0),
        ..ends
    };
    model.lay(ends, &mut laid);
    assert_eq!(laid.positions.len(), 8);
    let lows: Vec<f32> = laid.positions.chunks(4).map(|quad| quad[0].x).collect();
    assert_eq!(lows, [0.0, 10.0]);
    assert_eq!(laid.positions.last().unwrap().x, 20.0);
}

#[test]
fn a_fixed_bridge_stretches_its_left_section_from_end_to_end_square_to_its_rise() {
    let model = BridgeModel::of(section(-10.0, 10.0, 1.0), None, None);
    let mut laid = LaidSections::default();
    // From the origin to (0, 30, 40), 50 long, rising 0.8 of each step along it: `x` takes the
    // whole line over the left section's 10, across is `−x`, and up leans back along `y` square
    // to the line.
    let ends = BridgeEnds {
        from: Vec3::ZERO,
        to: Vec3::new(0.0, 30.0, 40.0),
        scale: 1.0,
    };
    model.lay(ends, &mut laid);
    let rise = 40.0_f32 / 50.0;
    let up = Vec3::new(0.0, -rise, (1.0 - rise * rise).sqrt());
    let across = Vec3::NEG_X;
    assert_eq!(laid.positions[0], across * -2.0 + up);
    assert_eq!(
        laid.positions[1],
        Vec3::new(0.0, 30.0, 40.0) + across * -2.0 + up
    );
    assert_eq!(laid.positions[2], across * 6.0 + up);
    // Up is square to the line, as the original's is only along `x`.
    assert!(up.dot(Vec3::new(0.0, 30.0, 40.0)).abs() < 1e-5);
    // The normals, square to the stretched faces, are up.
    for normal in &laid.normals {
        assert!((*normal - up).length() < 1e-6, "{normal}");
    }
    // Ends less than 1 apart are taken as 1 along their line.
    let mut laid = LaidSections::default();
    let ends = BridgeEnds {
        from: Vec3::ZERO,
        to: Vec3::new(0.5, 0.0, 0.0),
        scale: 1.0,
    };
    model.lay(ends, &mut laid);
    assert_eq!(laid.positions[1], Vec3::new(1.0, -2.0, 1.0));
}

#[test]
fn a_span_repeats_no_more_than_the_original_s_buffer_draws_of_one_bridge() {
    // (12,000 − 8) / 4 spans of 4 vertices each.
    assert_eq!(spanned().most_spans(), 2998);
    let mut laid = LaidSections::default();
    let ends = BridgeEnds {
        from: Vec3::ZERO,
        to: Vec3::new(1_000_000.0, 0.0, 0.0),
        scale: 1.0,
    };
    spanned().lay(ends, &mut laid);
    assert_eq!(laid.positions.len(), 8 + 2998 * 4);
}
