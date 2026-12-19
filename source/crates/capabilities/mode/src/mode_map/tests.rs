use campfire_common::Ticks;
use campfire_declarations::ByIdBuilder;
use campfire_geometry::{Bounds, PolygonError};
use campfire_math::Distance;
use campfire_navigation::{
    DeckBook, DeckData, DeckLayer, DeckLayerData, MapNavigationData, MapPathsData, MapProblem,
    ModeNavigationData, Navigation, NavigationDataError, PathData, PathWalk, RailEngineSpec,
    RailLineData, WalkCheck, Walker, WalkerKinds, WallData, WallNames,
};
use campfire_units::{
    BodyShape, DeckProblem, Layer, MapBook, MapPointError, Surface, Surfaces, WallBook,
};
use campfire_values::Relation;

use super::*;
use crate::map_data::{MarkerData, PlacedUnitData};
use crate::map_player_data::{MapPlayerData, MapPlays};

/// The second layer, as an RTS's air.
const AIR: Layer = Layer::new(1);

/// A walker of `radius` on the first layer.
const fn ground(radius: Num) -> Walker {
    Walker {
        layer: Layer::FIRST,
        radius: Distance::new(radius).unwrap(),
        tramples: false,
        surfaces: Surfaces::FIRST,
    }
}

/// A corridor 10 m by 4 m in half-meter cells, a lane along z = 2 from (1, 2) to (9, 2), towers
/// at `towers`, a creep on the west spawn at (1, 1), which walks and so blocks nothing, and a camp
/// marker at `camp`.
fn corridor(towers: &[(i64, i64)], camp: (i64, i64)) -> MapData {
    let point = MapPoint::ground;
    let placed = |unit_type, (x, z)| PlacedUnitData::new(unit_type, "west", point(x, z));
    let marker = |name, (x, z)| MarkerData::tagged(name, &[name], point(x, z));
    let bounds = Bounds::new([Num::int(0), Num::int(0)], [Num::int(10), Num::int(4)]).unwrap();
    let mut map = MapData::planar(bounds)
        .with(MapNavigationData {
            cell: Num::HALF,
            walls: Vec::new(),
            decks: Vec::new(),
        })
        .with(MapPathsData(vec![PathData {
            name: DeclaredName::new("lane").unwrap(),
            points: vec![point(1, 2), point(9, 2)],
            walk: PathWalk::Once,
        }]));
    map.units = towers
        .iter()
        .map(|&at| placed("tower", at))
        .chain([placed("creep", (1, 1))])
        .collect();
    map.markers = vec![marker("spawn", (1, 1)), marker("camp", camp)];
    map
}

/// The layers `rules` declares, by layer.
fn layer_table(rules: &ModeNavigationData) -> Names<Layer> {
    Names::unique(rules.layers.iter().map(DeclaredName::as_str))
}

/// The names of the surfaces `rules` declares.
fn surface_table(rules: &ModeNavigationData) -> Names<Surface> {
    Names::unique(rules.surfaces.iter().map(DeclaredName::as_str))
}

/// The walls of `map`, on the layers and of the surfaces `rules` declares.
fn walls_of(map: &MapData, rules: &ModeNavigationData) -> Result<WallBook, NavigationDataError> {
    let ground = MapBook::of(map.sections(), None).unwrap();
    let names = WallNames {
        layers: Some(&layer_table(rules)),
        surfaces: Some(&surface_table(rules)),
    };
    Navigation::walls_of(&ground, map.sections(), names)
}

/// `map` resolved as a mode of one team, `west`, of `rules`, and checked walkable for `walkers`,
/// its placed units' bodies by their types' names as `body_of` gives them.
fn check_walkable(
    map: &MapData,
    walkers: &[Walker],
    rules: &ModeNavigationData,
    body_of: impl Fn(&str) -> Option<BodyForm>,
) -> Result<(), MapProblem> {
    const TYPES: [&str; 4] = ["tower", "creep", "cloud", "crate"];
    let unit_type = |name: &str| {
        let at = TYPES.iter().position(|&held| held == name)?;
        Some(UnitType::new(u16::try_from(at).unwrap()))
    };
    let teams = [TeamManifest {
        name: DeclaredName::new("west").unwrap(),
        player_slots: 0,
        most: None,
    }];
    let layers = layer_table(rules);
    let ground = MapBook::of(map.sections(), None).unwrap();
    let navigation = NavigationBook::of(&ground, map.sections()).unwrap();
    let walls = walls_of(map, rules).unwrap();
    let deck = DeckLayer::of(rules.deck.as_ref(), Some(&layers)).unwrap();
    let decks = DeckBook::of(&ground, deck, map.sections()).unwrap();
    let input = MapInput {
        map,
        relations: &[],
        teams: Arc::new(ModeMap::team_names(&teams).unwrap()),
        paths: Some(&navigation.paths),
        rails: None,
        variations: None,
    };
    let map = ModeMap::of(input, unit_type).unwrap();
    let name = |unit_type: UnitType| TYPES[unit_type.index()];
    let named = |unit_type| DeclaredName::new(name(unit_type)).unwrap();
    let body = |unit_type, _| body_of(name(unit_type));
    let kinds: WalkerKinds = walkers.iter().copied().collect();
    let check = WalkCheck {
        ground: &ground,
        navigation: &navigation,
        walls: &walls,
        decks: &decks,
        walkers: &kinds,
        placed: &map.placed_bodies(body, |_| false),
        spawns: &map.spawn_points(&rules.spawn_tags),
    };
    check.run(named)
}

/// The corridor's bodies: a tower of 0.9 m on the ground, a cloud of the same width in the air.
fn corridor_body(unit_type: &str) -> Option<BodyForm> {
    let tower = BodyShape::circle(Num::from_bits((9 << Num::FRAC_BITS) / 10)).unwrap();
    match unit_type {
        "tower" => Some(BodyForm::new(tower, Layer::FIRST)),
        "cloud" => Some(BodyForm::new(tower, AIR)),
        _ => None,
    }
}

#[test]
fn a_map_loads_only_if_the_widest_walker_reaches_every_waypoint_and_stands_on_every_marker() {
    // Walkers of 0.5 m in the corridor. Towers at (5, 0) and (5, 4) block the centers closer than
    // 1.4 m, z up to 1.25 and from 2.75 at x = 4.75 and 5.25, which leaves z = 1.75 and 2.25 open:
    // a gap a walker passes. One more at (5, 2) closes it.
    let half = Num::HALF;
    let point = MapPoint::ground;
    let placed = |unit_type, (x, z)| PlacedUnitData::new(unit_type, "west", point(x, z));
    let rules = ModeNavigationData {
        spawn_tags: ["spawn", "camp"]
            .map(|tag| DeclaredName::new(tag).unwrap())
            .into(),
        ..ModeNavigationData::default()
    };
    let check = |towers: &[(i64, i64)], neutral| {
        check_walkable(
            &corridor(towers, neutral),
            &[ground(half)],
            &rules,
            corridor_body,
        )
    };
    assert_eq!(check(&[(5, 0), (5, 4)], (8, 3)), Ok(()));
    let unreachable = MapProblem::WaypointUnreachable {
        path: DeclaredName::new("lane").unwrap(),
        waypoint: 1,
    };
    assert_eq!(check(&[(5, 0), (5, 2), (5, 4)], (8, 3)), Err(unreachable));
    // A tower 1 m from the lane's end, (9, 2), or from the spawn marker, (1, 1), or from the camp
    // marker, (8, 3): closer than 1.4 m.
    let blocked = MapProblem::WaypointBlocked {
        path: DeclaredName::new("lane").unwrap(),
        waypoint: 1,
    };
    assert_eq!(check(&[(9, 3)], (8, 1)), Err(blocked));
    let blocked = |marker: &str| {
        let marker = DeclaredName::new(marker).unwrap();
        Err(MapProblem::MarkerBlocked { marker })
    };
    assert_eq!(check(&[(2, 1)], (8, 3)), blocked("spawn"));
    assert_eq!(check(&[(7, 3)], (8, 3)), blocked("camp"));
    // A marker of no spawn tag of the mode's is not checked: with `spawn` alone, the tower by the
    // camp loads.
    let spawn_only = ModeNavigationData {
        spawn_tags: vec![DeclaredName::new("spawn").unwrap()],
        ..ModeNavigationData::default()
    };
    let by_camp = corridor(&[(7, 3)], (8, 3));
    assert_eq!(
        check_walkable(&by_camp, &[ground(half)], &spawn_only, corridor_body),
        Ok(())
    );

    // Each layer's widest walker is checked against the bodies of its layer alone: an air walker
    // passes over the towers that close the lane, and a cloud by the camp blocks it there, but
    // not a walker on the ground.
    let flyer = Walker {
        layer: AIR,
        radius: Distance::new(half).unwrap(),
        tramples: false,
        surfaces: Surfaces::FIRST,
    };
    let both = [ground(half), flyer];
    let closed = corridor(&[(5, 0), (5, 2), (5, 4)], (8, 3));
    assert_eq!(
        check_walkable(&closed, &[flyer], &rules, corridor_body),
        Ok(())
    );
    assert_eq!(
        check_walkable(&closed, &both, &rules, corridor_body),
        Err(MapProblem::WaypointUnreachable {
            path: DeclaredName::new("lane").unwrap(),
            waypoint: 1,
        })
    );
    let mut clouded = corridor(&[(5, 0), (5, 4)], (8, 3));
    clouded.units.push(placed("cloud", (7, 3)));
    assert_eq!(
        check_walkable(&clouded, &[ground(half)], &rules, corridor_body),
        Ok(())
    );
    assert_eq!(
        check_walkable(&clouded, &both, &rules, corridor_body),
        blocked("camp")
    );
    assert_eq!(check_walkable(&clouded, &[], &rules, corridor_body), Ok(()));
}

#[test]
fn a_wall_closes_a_way_and_loads_only_as_a_simple_polygon_on_a_declared_layer() {
    let half = Num::HALF;
    let point = MapPoint::ground;
    let rules = ModeNavigationData::default();
    let flyer = Walker {
        layer: AIR,
        radius: Distance::new(half).unwrap(),
        tramples: false,
        surfaces: Surfaces::FIRST,
    };
    let both = [ground(half), flyer];
    // A wall on the ground across the map from x = 5 to 6 closes the lane as the towers do, and
    // the air walker flies over it; a wall round the spawn marker leaves the walker no place
    // there. A wall's points must be in the map's bounds, on a layer the mode declares, and make
    // a simple polygon.
    let wall = |layer: Option<&str>, points: &[(i64, i64)]| WallData {
        layer: layer.map(|layer| DeclaredName::new(layer).unwrap()),
        surface: None,
        points: points.iter().map(|&(x, z)| point(x, z)).collect(),
    };
    let walled = |walls: Vec<WallData>| {
        let mut walled = corridor(&[], (8, 3));
        let navigation = walled.section_mut::<MapNavigationData>();
        navigation.unwrap().walls = walls;
        walled
    };
    let across = walled(vec![wall(None, &[(5, 0), (6, 0), (6, 4), (5, 4)])]);
    assert_eq!(
        check_walkable(&across, &[flyer], &rules, corridor_body),
        Ok(())
    );
    assert_eq!(
        check_walkable(&across, &both, &rules, corridor_body),
        Err(MapProblem::WaypointUnreachable {
            path: DeclaredName::new("lane").unwrap(),
            waypoint: 1,
        })
    );
    let spawning = ModeNavigationData {
        spawn_tags: vec![DeclaredName::new("spawn").unwrap()],
        ..ModeNavigationData::default()
    };
    let round = walled(vec![wall(None, &[(0, 0), (2, 0), (2, 2), (0, 2)])]);
    let spawn = DeclaredName::new("spawn").unwrap();
    let blocked = Err(MapProblem::MarkerBlocked { marker: spawn });
    assert_eq!(
        check_walkable(&round, &both, &spawning, corridor_body),
        blocked
    );
    let air = DeclaredName::new("air").unwrap();
    let layered = ModeNavigationData {
        layers: vec![DeclaredName::new("ground").unwrap(), air.clone()],
        ..ModeNavigationData::default()
    };
    let refused = [
        (
            wall(Some("air"), &[(5, 0), (6, 0), (6, 4)]),
            &rules,
            NavigationDataError::UnknownLayer(air),
        ),
        (
            wall(None, &[(5, 0), (6, 0), (6, 5)]),
            &rules,
            NavigationDataError::Point(MapPointError::OutOfBounds),
        ),
        (
            wall(None, &[(5, 0), (6, 0)]),
            &rules,
            NavigationDataError::Wall {
                wall: 0,
                problem: PolygonError::TooFewPoints,
            },
        ),
        (
            wall(Some("air"), &[(5, 0), (6, 4), (6, 0), (5, 4)]),
            &layered,
            NavigationDataError::Wall {
                wall: 0,
                problem: PolygonError::EdgesMeet {
                    first: 0,
                    second: 2,
                },
            },
        ),
    ];
    for (wall, rules, error) in refused {
        assert_eq!(walls_of(&walled(vec![wall]), rules), Err(error));
    }
    let lifted = walled(vec![wall(Some("air"), &[(5, 0), (6, 0), (6, 4)])]);
    let walls = walls_of(&lifted, &layered).unwrap();
    assert_eq!(
        walls
            .walls()
            .iter()
            .map(|wall| (wall.layer, wall.surface))
            .collect::<Vec<_>>(),
        [(AIR, None)]
    );
    // A wall of a surface takes the surface the mode declares by its name, and one the mode
    // does not declare is refused; water across the lane walls it for the ground walker as a
    // wall of no surface does, and a boat, which moves on water alone, widens no layer the walk
    // checks (04-capabilities/navigation.md, A walker moves on its surfaces).
    let water = DeclaredName::new("water").unwrap();
    let surfaced = ModeNavigationData {
        surfaces: vec![DeclaredName::new("ground").unwrap(), water.clone()],
        ..ModeNavigationData::default()
    };
    let wet = |points: &[(i64, i64)]| WallData {
        surface: Some(water.clone()),
        ..wall(None, points)
    };
    let lake = walled(vec![wet(&[(5, 0), (6, 0), (6, 4), (5, 4)])]);
    assert_eq!(
        walls_of(&lake, &rules),
        Err(NavigationDataError::UnknownSurface(water.clone()))
    );
    let walls = walls_of(&lake, &surfaced).unwrap();
    assert_eq!(
        walls
            .walls()
            .iter()
            .map(|wall| (wall.layer, wall.surface))
            .collect::<Vec<_>>(),
        [(Layer::FIRST, Some(Surface::new(1)))]
    );
    assert_eq!(
        check_walkable(&lake, &both, &surfaced, corridor_body),
        Err(MapProblem::WaypointUnreachable {
            path: DeclaredName::new("lane").unwrap(),
            waypoint: 1,
        })
    );
    let boat = Walker {
        radius: Distance::new(Num::int(2)).unwrap(),
        surfaces: Surfaces::NONE.with(Surface::new(1)),
        ..ground(half)
    };
    assert_eq!(
        check_walkable(&across, &[flyer, boat], &rules, corridor_body),
        Ok(())
    );
}

#[test]
fn a_low_deck_walls_the_ground_below_it_and_decks_load_only_apart_on_a_declared_deck_layer() {
    // A deck across the corridor from (5, 0) to (5, 4), 2 m wide, over flat ground: at 1 m it
    // stands under the clearance of 2 m and walls the lane as a wall does; at 3 m the lane runs
    // under it. Rising from 1 m at z = 0 to 3 m at z = 4, it stands under 2 m below z = 2 alone,
    // 1 + 2 × 1.75 / 4 = 1.875 m over the last row of cells it walls, so the walker goes round
    // over its higher half.
    let point = MapPoint::ground;
    let rules = ModeNavigationData {
        layers: ["ground", "air", "deck"]
            .map(|name| DeclaredName::new(name).unwrap())
            .to_vec(),
        deck: Some(DeckLayerData {
            layer: DeclaredName::new("deck").unwrap(),
            over: DeclaredName::new("ground").unwrap(),
            clearance: Num::int(2),
        }),
        ..ModeNavigationData::default()
    };
    let deck = |from: (i64, i64), to: (i64, i64), width: i64, heights: [Num; 2]| DeckData {
        from: point(from.0, from.1),
        to: point(to.0, to.1),
        width: Num::int(width),
        heights,
    };
    let decked = |decks: Vec<DeckData>| {
        let mut decked = corridor(&[], (8, 3));
        decked.section_mut::<MapNavigationData>().unwrap().decks = decks;
        decked
    };
    let walker = [ground(Num::HALF)];
    let at = |height: i64| [Num::int(height); 2];
    let rising = [Num::int(1), Num::int(3)];
    for (heights, walked) in [(at(1), Err(1)), (at(3), Ok(())), (rising, Ok(()))] {
        let map = decked(vec![deck((5, 0), (5, 4), 2, heights)]);
        let walked = walked.map_err(|waypoint| MapProblem::WaypointUnreachable {
            path: DeclaredName::new("lane").unwrap(),
            waypoint,
        });
        assert_eq!(
            check_walkable(&map, &walker, &rules, corridor_body),
            walked,
            "{heights:?}"
        );
    }
    // The low deck walls the ground alone: an air walker flies on under it.
    let air = Walker {
        layer: AIR,
        radius: Distance::new(Num::HALF).unwrap(),
        tramples: false,
        surfaces: Surfaces::FIRST,
    };
    let low = decked(vec![deck((5, 0), (5, 4), 2, at(1))]);
    assert_eq!(check_walkable(&low, &[air], &rules, corridor_body), Ok(()));
    // A wall from x = 4 to 6 closes the lane, and a low deck along it from (3, 2) to (7, 2) joins
    // its halves across its entries, x below 3 and past 7.
    let chasm = |decks: Vec<DeckData>| {
        let mut map = decked(decks);
        map.section_mut::<MapNavigationData>().unwrap().walls = vec![WallData {
            layer: None,
            surface: None,
            points: vec![point(4, 0), point(6, 0), point(6, 4), point(4, 4)],
        }];
        map
    };
    let closed = MapProblem::WaypointUnreachable {
        path: DeclaredName::new("lane").unwrap(),
        waypoint: 1,
    };
    let bridged = chasm(vec![deck((3, 2), (7, 2), 2, at(1))]);
    assert_eq!(
        check_walkable(&chasm(Vec::new()), &walker, &rules, corridor_body),
        Err(closed)
    );
    assert_eq!(
        check_walkable(&bridged, &walker, &rules, corridor_body),
        Ok(())
    );
    let layers = layer_table(&rules);
    let loaded = |map: &MapData, rules: &ModeNavigationData| {
        let ground = MapBook::of(map.sections(), None).unwrap();
        let deck = DeckLayer::of(rules.deck.as_ref(), Some(&layers))?;
        DeckBook::of(&ground, deck, map.sections())
    };
    let one = deck((5, 0), (5, 4), 2, at(1));
    let refused = [
        (
            vec![one.clone()],
            ModeNavigationData::default(),
            NavigationDataError::NoDeckLayer,
        ),
        (
            vec![deck((5, 0), (5, 5), 2, at(1))],
            rules.clone(),
            NavigationDataError::Point(MapPointError::OutOfBounds),
        ),
        (
            vec![deck((5, 1), (5, 1), 2, at(1))],
            rules.clone(),
            NavigationDataError::Deck {
                deck: 0,
                problem: DeckProblem::EndsMeet,
            },
        ),
        (
            vec![deck((5, 0), (5, 4), 0, at(1))],
            rules.clone(),
            NavigationDataError::Deck {
                deck: 0,
                problem: DeckProblem::Width,
            },
        ),
        (
            vec![
                one.clone(),
                deck((7, 2), (8, 2), 1, at(1)),
                deck((2, 2), (6, 2), 1, at(1)),
            ],
            rules.clone(),
            NavigationDataError::DecksOverlap {
                first: 0,
                second: 2,
            },
        ),
    ];
    for (decks, rules, error) in refused {
        assert_eq!(loaded(&decked(decks), &rules), Err(error));
    }
    let named = |layer: &str, over: &str| ModeNavigationData {
        deck: Some(DeckLayerData {
            layer: DeclaredName::new(layer).unwrap(),
            over: DeclaredName::new(over).unwrap(),
            clearance: Num::int(2),
        }),
        ..rules.clone()
    };
    let unknown = NavigationDataError::UnknownLayer(DeclaredName::new("bridge").unwrap());
    assert_eq!(
        loaded(&decked(Vec::new()), &named("bridge", "ground")),
        Err(unknown.clone())
    );
    assert_eq!(
        loaded(&decked(Vec::new()), &named("deck", "bridge")),
        Err(unknown)
    );
    let itself = NavigationDataError::DeckOverItself(DeclaredName::new("deck").unwrap());
    assert_eq!(
        loaded(&decked(Vec::new()), &named("deck", "deck")),
        Err(itself)
    );
    // With no decks, a mode with no deck layer loads none, and one with it loads its layer.
    let none = loaded(&decked(Vec::new()), &ModeNavigationData::default()).unwrap();
    assert_eq!(none, DeckBook::default());
    let two = loaded(&decked(vec![one, deck((7, 2), (8, 2), 1, at(1))]), &rules).unwrap();
    let deck_layer = two.layer.unwrap();
    assert_eq!(deck_layer.layer, Layer::new(2));
    assert_eq!(deck_layer.over, Layer::FIRST);
    assert_eq!(deck_layer.clearance, Num::int(2));
    assert_eq!(deck_layer.decks.len(), 2);
}

#[test]
fn a_placed_box_lies_within_the_bounds_and_may_overlap_the_walls_and_the_bodies_that_stand() {
    // Boxes of 2 by 2 m, a tower of 0.9 m at (5, 2), and a building from (6, 0) to (8, 1), in the
    // corridor from (0, 0) to (10, 4). A box at (3, 2) clears the tower; one at (4.2, 2) overlaps
    // it, and loads, as the bodies block alike (04-capabilities/navigation.md, Placed obstacles may
    // overlap). One at (7, 1.5) overlaps the building's wall, and loads too, as one at (7, 2.5)
    // does. One at (9.5, 2) reaches past the bounds, and is refused. Two side by side at (1, 2) and
    // (3, 2) touch, and two at (1, 2) and (2.5, 2) overlap: both load.
    let point = MapPoint::ground;
    let rules = ModeNavigationData::default();
    let body_of = |unit_type: &str| match unit_type {
        "crate" => BodyShape::box_sized([Num::int(2), Num::int(2)])
            .map(|shape| BodyForm::new(shape, Layer::FIRST)),
        other => corridor_body(other),
    };
    let check = |boxes: &[(Num, Num)], walled: bool| {
        let mut map = corridor(&[(5, 2)], (8, 3));
        map.section_mut::<MapPathsData>().unwrap().0.clear();
        map.markers.clear();
        if walled {
            let corner = |x, z| point(x, z);
            map = map.with(MapNavigationData {
                cell: Num::HALF,
                walls: vec![WallData {
                    layer: None,
                    surface: None,
                    points: vec![corner(6, 0), corner(8, 0), corner(8, 1), corner(6, 1)],
                }],
                decks: Vec::new(),
            });
        }
        let placed = boxes.iter().map(|&(x, z)| PlacedUnitData {
            position: MapPoint::Ground([x, z]),
            ..PlacedUnitData::new("crate", "west", point(0, 0))
        });
        map.units.extend(placed);
        check_walkable(&map, &[ground(Num::HALF)], &rules, body_of)
    };
    let blocked = |unit| {
        Err(MapProblem::BoxOutside {
            unit,
            unit_type: DeclaredName::new("crate").unwrap(),
        })
    };
    let num = |text: &str| text.parse::<Num>().unwrap();
    // The tower and the creep come first among the placed units, at 0 and 1.
    assert_eq!(check(&[(num("3"), num("2"))], false), Ok(()));
    assert_eq!(check(&[(num("4.2"), num("2"))], false), Ok(()));
    assert_eq!(check(&[(num("7"), num("1.5"))], true), Ok(()));
    assert_eq!(check(&[(num("7"), num("2.5"))], true), Ok(()));
    assert_eq!(check(&[(num("9.5"), num("2"))], false), blocked(2));
    assert_eq!(
        check(&[(num("1"), num("2")), (num("3"), num("2"))], false),
        Ok(())
    );
    assert_eq!(
        check(&[(num("1"), num("2")), (num("2.5"), num("2"))], false),
        Ok(())
    );
}

#[test]
fn a_team_table_refuses_a_name_twice_and_a_most_below_the_player_slots() {
    let team = |name: &str, player_slots, most| TeamManifest {
        name: DeclaredName::new(name).unwrap(),
        player_slots,
        most,
    };
    let names = |teams: &[TeamManifest]| ModeMap::team_names(teams).map(|names| names.len());
    // A most of the player slots, or above them, or none, which is the player slots.
    assert_eq!(
        names(&[
            team("a", 2, Some(2)),
            team("b", 1, Some(8)),
            team("c", 3, None)
        ]),
        Ok(3)
    );
    assert_eq!(
        names(&[team("a", 2, Some(1))]),
        Err(ModeError::TeamMost(DeclaredName::new("a").unwrap()))
    );
    assert_eq!(
        names(&[team("a", 1, None), team("a", 1, None)]),
        Err(ModeError::RepeatedTeam(DeclaredName::new("a").unwrap()))
    );
}

#[test]
fn a_map_declares_its_players_owns_its_units_by_them_and_sets_its_teams_relations_again() {
    // Teams west, east and wild. The mode makes west and east friends, sharing vision, and wild
    // neutral to west, which is hostile back; the map makes west and east hostile, which wins, and
    // declares two players, the first of west, the second of east. A tower of west owned by the
    // first player resolves to player slot 0; one of west owned by the second, of east, and one
    // owned by a third, past the players, are refused, as a player of a team the mode lacks is.
    let teams = ["west", "east", "wild"].map(|name| TeamManifest {
        name: DeclaredName::new(name).unwrap(),
        player_slots: 0,
        most: None,
    });
    let pair = |a: &str, b: &str, relation, vision| RelationData {
        teams: [DeclaredName::new(a).unwrap(), DeclaredName::new(b).unwrap()],
        relation,
        back: None,
        vision,
    };
    let mode = [
        pair("west", "east", Relation::Friendly, true),
        RelationData {
            back: Some(Relation::Hostile),
            ..pair("west", "wild", Relation::Neutral, true)
        },
    ];
    let player = |team: &str| MapPlayerData {
        name: format!("Player of {team}"),
        team: DeclaredName::new(team).unwrap(),
        plays: MapPlays::Nobody,
        picks: BTreeMap::new(),
    };
    let resolve = |owner: u32, players: Vec<MapPlayerData>| {
        let bounds = Bounds::new([Num::int(0), Num::int(0)], [Num::int(10), Num::int(4)]).unwrap();
        let mut map = MapData::planar(bounds);
        map.players = players;
        map.relations = vec![pair("east", "west", Relation::Hostile, false)];
        map.units = vec![PlacedUnitData {
            owner: Some(owner),
            ..PlacedUnitData::new("tower", "west", MapPoint::ground(5, 2))
        }];
        let input = MapInput {
            map: &map,
            relations: &mode,
            teams: Arc::new(ModeMap::team_names(&teams).unwrap()),
            paths: None,
            rails: None,
            variations: None,
        };
        ModeMap::of(input, |_| Some(UnitType::new(0)))
    };
    let resolved = resolve(0, vec![player("west"), player("east")]).unwrap();
    let [west, east, wild] = [0, 1, 2].map(Team::new);
    assert_eq!(
        resolved.players,
        [
            MapPlayer {
                name: "Player of west".into(),
                team: west,
            },
            MapPlayer {
                name: "Player of east".into(),
                team: east,
            },
        ]
    );
    assert_eq!(resolved.placed[0].owner, Some(PlayerSlot::new(0)));
    assert_eq!(resolved.relations.between(west, east), Relation::Hostile);
    assert!(!resolved.relations.see_as_one(west, east));
    assert_eq!(resolved.relations.between(west, wild), Relation::Neutral);
    assert_eq!(resolved.relations.between(wild, west), Relation::Hostile);
    assert_eq!(resolved.relations.between(wild, east), Relation::Hostile);
    let tower = || ModeError::Owner(DeclaredName::new("tower").unwrap());
    let players = || vec![player("west"), player("east")];
    assert_eq!(resolve(1, players()).unwrap_err(), tower());
    assert_eq!(resolve(2, players()).unwrap_err(), tower());
    assert_eq!(
        resolve(0, vec![player("west"), player("north")]).unwrap_err(),
        ModeError::UnknownTeam(DeclaredName::new("north").unwrap())
    );
}

#[test]
fn a_maps_railcars_couple_behind_the_engine_before_them_and_stand_apart_from_the_walk_check() {
    const TYPES: [&str; 4] = ["engine", "car", "longcar", "tower"];
    // Two rails. An engine of 4 m, a car of 2 and a car of 3 on the first, with an engine of the
    // second between them: the first engine's front at 0, the first car's at −4 and the second's at
    // −6, the second engine's at 0 again. None of them is a body the map's walk check meets.
    let bounds = Bounds::new([Num::int(0), Num::int(0)], [Num::int(10), Num::int(4)]).unwrap();
    let line = || RailLineData {
        points: vec![MapPoint::ground(0, 0), MapPoint::ground(9, 0)],
        closed: false,
        stops: Vec::new(),
        covered: Vec::new(),
    };
    let ground = MapBook::of(MapData::planar(bounds).sections(), None).unwrap();
    let rails = RailBook::of_lines(&ground, vec![line(), line()]);
    let spec = |length: i64, engine: bool| RailcarSpec {
        length: Num::int(length),
        friction: Num::ZERO,
        rest: Num::ONE,
        engine: engine.then_some(RailEngineSpec {
            top: Num::ONE,
            gain: Num::ONE,
            growth: Num::ZERO,
            start: Num::ONE,
            braking: Num::ONE,
            wait: Ticks::ZERO,
            leaves: None,
        }),
        strikes: Vec::new(),
    };
    let unit_type = |name: &str| {
        let at = TYPES.iter().position(|&held| held == name)?;
        Some(UnitType::new(u16::try_from(at).unwrap()))
    };
    let mut railcars = ByIdBuilder::default();
    for (name, spec) in [
        ("engine", spec(4, true)),
        ("car", spec(2, false)),
        ("longcar", spec(3, false)),
    ] {
        railcars.set(unit_type(name).unwrap(), spec);
    }
    let railcars = railcars.build();
    let teams = [TeamManifest {
        name: DeclaredName::new("west").unwrap(),
        player_slots: 0,
        most: None,
    }];
    let placed = |name: &str, rail: u32| PlacedUnitData {
        rail: Some(rail),
        ..PlacedUnitData::new(name, "west", MapPoint::ground(1, 1))
    };
    let resolve = |units: Vec<PlacedUnitData>| {
        let mut map = MapData::planar(bounds);
        map.units = units;
        let input = MapInput {
            map: &map,
            relations: &[],
            teams: Arc::new(ModeMap::team_names(&teams).unwrap()),
            paths: None,
            rails: Some(MapRails {
                lines: &rails,
                railcars: &railcars,
            }),
            variations: None,
        };
        ModeMap::of(input, unit_type)
    };
    let map = resolve(vec![
        placed("engine", 0),
        placed("engine", 1),
        placed("car", 0),
        placed("longcar", 0),
    ]);
    let map = map.unwrap();
    let couples: Vec<PlacedRailcar> = map.placed.iter().filter_map(|unit| unit.rail).collect();
    let coupled = |rail, engine, place, front: i64| PlacedRailcar {
        rail,
        engine,
        place,
        front: Num::int(front),
    };
    assert_eq!(
        couples,
        [
            coupled(0, 0, 0, 0),
            coupled(1, 1, 0, 0),
            coupled(0, 0, 1, -4),
            coupled(0, 0, 2, -6),
        ]
    );
    let circle = BodyShape::circle(Num::ONE).unwrap();
    let bodies = map.placed_bodies(|_, _| Some(BodyForm::new(circle, Layer::FIRST)), |_| false);
    assert_eq!(bodies.len(), 0);
    // A car before any engine of its rail, a rail the map lacks and a type of no railcar are
    // refused.
    let refused = |units: Vec<PlacedUnitData>, name: &str, rail: u32| {
        let error = ModeError::Railcar {
            unit_type: DeclaredName::new(name).unwrap(),
            rail,
        };
        assert_eq!(resolve(units).unwrap_err(), error);
    };
    refused(vec![placed("engine", 0), placed("car", 1)], "car", 1);
    refused(vec![placed("engine", 2)], "engine", 2);
    refused(vec![placed("engine", 0), placed("tower", 0)], "tower", 0);
}
