use super::*;
use crate::zero_hour::format::map::map_object::object_state::ObjectState;
use crate::zero_hour::install::samples::FixtureInstall;
use crate::zero_hour::looks::model_assets::ModelAssets;

/// The flags of a drawn bridge's ends.
const START: u32 = 0x10;
const END: u32 = 0x20;

/// The bridges: `Span` of the fixture's `Span.w3d` at half its size, drawn with the fixture's
/// rock; `Lost`, of a model no file holds.
const ROADS: &[u8] = b"Bridge Span
  BridgeModelName = Span
  BridgeScale = 0.5
  Texture = Rock.tga
End
Bridge Lost
  BridgeModelName = Gone
End
";

/// An object of `template` at `[x, y]`, of `flags`.
fn object(template: &str, [x, y]: [f32; 2], flags: u32) -> MapObject {
    MapObject {
        position: [x, y, 0.0],
        angle: 0.0,
        flags,
        template: template.to_owned(),
        name: None,
        waypoint: None,
        owner: String::new(),
        state: ObjectState::default(),
    }
}

/// The bridges of `objects`, of `ROADS`, their models loaded from the fixture install, on a flat
/// ground.
fn laid(objects: &[MapObject]) -> Result<MapBridges, MapError> {
    let FixtureInstall {
        test_dir: _dir,
        install,
    } = FixtureInstall::new();
    let mut roads = RoadsIni::default();
    roads.read(ROADS).unwrap();
    let mut models = BridgeModels::default();
    models
        .load(objects, &roads, &mut ModelAssets::new(&install))
        .unwrap();
    MapBridges::of(BridgeSources {
        objects,
        roads: &roads,
        models: &models,
        ground: &Ground::default(),
    })
}

#[test]
fn a_start_and_the_end_after_it_lay_a_deck_and_draw_the_template_s_model() {
    let objects = [
        object("Span", [0.0, 0.0], START),
        object("Span", [100.0, 0.0], END),
        // A template no bridge of `Roads.ini` names, and one whose model no file holds.
        object("Nope", [0.0, 50.0], START),
        object("Nope", [100.0, 50.0], END),
        object("Lost", [0.0, 50.0], START),
        object("Lost", [100.0, 50.0], END),
        // A start of no end after it lays nothing, and the object after it is read again.
        object("Span", [0.0, 200.0], START),
        object("Rock", [0.0, 200.0], 0),
        // A bridge over the first, and one whose ends meet.
        object("Span", [50.0, 0.0], START),
        object("Span", [150.0, 0.0], END),
        object("Span", [0.0, 50.0], START),
        object("Span", [0.0, 50.0], END),
        object("Span", [0.0, 100.0], START),
        object("Span", [100.0, 100.0], END),
        // A start at the list's end has no end.
        object("Span", [0.0, 300.0], START),
    ];
    let bridges = laid(&objects).unwrap();
    // The model's sides lie from −2 to 6 across, at half its size 4 wide, their middle 1 to the
    // left of each bridge, `+y`, the engine's `−z`, each end 0.25 over the flat ground.
    let deck = |y: i64| DeckData {
        from: MapPoint::Ground([Num::ZERO, Num::int(-y - 1)]),
        to: MapPoint::Ground([Num::int(100), Num::int(-y - 1)]),
        width: Num::int(4),
        heights: [MapBridges::FLOAT; 2],
    };
    assert_eq!(bridges.decks, [deck(0), deck(100)]);
    let dropped: Vec<(&str, BridgeDropCause)> = (bridges.dropped.iter())
        .map(|dropped| (dropped.name.as_str(), dropped.cause))
        .collect();
    assert_eq!(
        dropped,
        [
            ("Nope", BridgeDropCause::NoTemplate),
            ("Lost", BridgeDropCause::NoModel),
            ("Span", BridgeDropCause::Overlaps),
            ("Span", BridgeDropCause::NoDeck),
        ]
    );
    // The three bridges drawn, the one over the first among them, each 100 long, of 4 spans, so
    // 6 sections of 2 triangles, from the first's start, on glTF's axes: its first vertex, the
    // left section's least, lies 1 to the right, `−y`, the engine's `+z`, and 0.5 up, its height
    // of 1 at half the size.
    let laid = bridges.laid.unwrap();
    assert_eq!(laid.position, [Num::ZERO; 2]);
    assert_eq!(laid.bridges, 3);
    let mesh = &laid.mesh;
    assert_eq!(mesh.positions.len(), 3 * 24);
    assert_eq!(mesh.positions[0], [0.0, 0.5, 1.0]);
    // The bridge over the first starts 50 along `x`; the last 100 along `y`, the engine's `−z`.
    assert_eq!(mesh.positions[24], [50.0, 0.5, 1.0]);
    assert_eq!(mesh.positions[48], [0.0, 0.5, -99.0]);
    assert_eq!(mesh.normals[0], [0.0, 1.0, 0.0]);
    assert_eq!(mesh.parts.len(), 1);
    assert_eq!(mesh.parts[0].texture, "Rock.tga");
    assert_eq!(mesh.parts[0].triangles.len(), 3 * 12);
    assert_eq!(mesh.parts[0].triangles[24], [48, 49, 50]);
}

#[test]
fn a_map_lays_no_more_bridges_than_the_original_and_none_of_an_end_past_a_number() {
    // 201 bridges, 10 apart, of the 200 the original takes.
    let objects: Vec<MapObject> = (0..201_u16)
        .flat_map(|at| {
            let y = f32::from(at) * 10.0;
            [
                object("Span", [0.0, y], START),
                object("Span", [100.0, y], END),
            ]
        })
        .collect();
    let bridges = laid(&objects).unwrap();
    assert_eq!(bridges.decks.len(), 200);
    assert_eq!(bridges.dropped, []);
    // A bridge the original fails to load takes no place among them.
    let mut lost = vec![
        object("Lost", [0.0, 0.0], START),
        object("Lost", [1.0, 0.0], END),
    ];
    lost.extend(objects);
    assert_eq!(laid(&lost).unwrap().decks.len(), 200);
    // An end the engine holds no number of.
    let far = [
        object("Span", [0.0, 0.0], START),
        object("Span", [f32::INFINITY, 0.0], END),
    ];
    assert!(matches!(laid(&far), Err(MapError::Placement(1))));
}
