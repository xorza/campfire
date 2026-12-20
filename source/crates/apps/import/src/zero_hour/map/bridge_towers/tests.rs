use campfire_math::Num;

use campfire_units::{CellSplit, HeightGrid};

use super::*;
use crate::zero_hour::format::ini::object_ini::ObjectIni;
use crate::zero_hour::format::map::map_object::object_state::ObjectState;

/// A landmark bridge 200 long and 40 wide, its towers' abutment 4 in radius, a bridge whose
/// tower has no look, that tower, and a bridge of no entry in `Roads.ini`.
const OBJECTS: &str = "Object Landmark
  KindOf = STRUCTURE BRIDGE
  IsBridge = Yes
  Geometry = BOX
  GeometryMajorRadius = 100.0
  GeometryMinorRadius = 20.0
  GeometryHeight = 2.0
End
Object Unseeing
  KindOf = STRUCTURE BRIDGE
  IsBridge = Yes
  Geometry = BOX
  GeometryMajorRadius = 100.0
  GeometryMinorRadius = 20.0
End
Object Unlisted
  KindOf = STRUCTURE BRIDGE
  IsBridge = Yes
  Geometry = BOX
  GeometryMajorRadius = 100.0
  GeometryMinorRadius = 20.0
End
Object Abutment
  KindOf = UNATTACKABLE STRUCTURE IMMOBILE BRIDGE_TOWER
  Geometry = BOX
  GeometryMajorRadius = 4.0
  GeometryMinorRadius = 4.0
End
Object Unseen
  KindOf = UNATTACKABLE STRUCTURE IMMOBILE BRIDGE_TOWER
  Geometry = BOX
  GeometryMajorRadius = 9.0
End
";

/// The landmark's towers: abutments at three corners, none at its end's left, which names an
/// object no INI holds; and a bridge of towers of no look.
const ROADS: &[u8] = b"Bridge Landmark
  TowerObjectNameFromLeft = Abutment
  TowerObjectNameFromRight = Abutment
  TowerObjectNameToLeft = Gone
  TowerObjectNameToRight = Abutment
End
Bridge Unseeing
  TowerObjectNameFromLeft = Unseen
End
";

/// The rules of `OBJECTS` and `ROADS`.
fn rules() -> ZeroHourRules {
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]));
    rules.roads.read(ROADS).unwrap();
    rules
}

#[test]
fn a_landmark_stands_on_its_towers_pushed_out_from_its_corners() {
    let rules = rules();
    let mut names = ImportNames::default();
    let looks = BTreeMap::from([(
        DeclaredName::new("abutment").unwrap(),
        ObjectLook::new(Vec::new()),
    )]);
    // At (500, 300) of the game's ground, 7 up, along `x`.
    let object = MapObject {
        position: [500.0, 300.0, 7.0],
        angle: 0.0,
        flags: 0,
        template: "Landmark".to_owned(),
        name: None,
        waypoint: None,
        owner: String::new(),
        state: ObjectState::default(),
    };
    let place = object.placement().unwrap();
    let placed = |template: &str| PlacedBridge {
        template: rules.objects.named(template).unwrap(),
        place,
        object: &object,
        at: 3,
    };
    let flat = Ground::default();
    let sources = TowerSources {
        rules: &rules,
        names: &mut names,
        object_looks: &looks,
        ground: &flat,
    };
    let towers = BridgeTowers::of(placed("Landmark"), sources).unwrap();
    // Its corners 100 along and 20 across from its middle, its start's left (400, 320) and right
    // (400, 280) and its end's right (600, 280), each pushed out across by the abutment's 4: to
    // the left, `+y`, for a left tower. The start's turned half a turn, as the game normalizes an
    // angle of π. Each stands 7 above the flat ground, at the bridge's height; on the engine's
    // ground plane, `z` is `−y`.
    let half_turn = MapObject::degrees_of(PI).unwrap();
    let tower = |[x, z]: [i64; 2], angle| ClientObject {
        look: DeclaredName::new("abutment").unwrap(),
        position: [Num::int(x), Num::int(z)],
        height: Num::int(7),
        angle,
        conditions: None,
    };
    assert_eq!(
        towers,
        [
            tower([400, -324], half_turn),
            tower([400, -276], half_turn),
            tower([600, -276], Num::ZERO),
        ]
    );
    assert_eq!(half_turn, MapObject::degrees_of(-PI).unwrap());
    // On a ground that rises 1 in 100 along `x`, 5 under the bridge's middle, each tower stands
    // as high as the bridge, 12: 8 over the ground at 400, 6 at 600.
    let grid = HeightGrid::new(
        [Num::ZERO, Num::int(-1000)],
        Num::int(1000),
        Num::ONE,
        2,
        vec![0, 10, 0, 10],
    );
    let ground = Ground::new(grid.unwrap(), CellSplit::ZeroTwo, None).unwrap();
    let rising = TowerSources {
        rules: &rules,
        names: &mut names,
        object_looks: &looks,
        ground: &ground,
    };
    let towers = BridgeTowers::of(placed("Landmark"), rising).unwrap();
    let heights: Vec<Num> = towers.iter().map(|tower| tower.height).collect();
    assert_eq!(heights, [8, 8, 6].map(Num::int));
    // A bridge whose tower has no look draws none, and its tower's name is taken; a bridge
    // `Roads.ini` does not list stands on none.
    for bridge in ["Unseeing", "Unlisted"] {
        let sources = TowerSources {
            rules: &rules,
            names: &mut names,
            object_looks: &looks,
            ground: &flat,
        };
        let towers = BridgeTowers::of(placed(bridge), sources).unwrap();
        assert_eq!(towers, [], "{bridge}");
    }
    let unseen = rules.objects.named("Unseen").unwrap();
    assert_eq!(names.take(unseen).unwrap().as_str(), "unseen");
}
