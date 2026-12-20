use std::convert::Infallible;

use campfire_common::DeclaredName;

use super::*;
use crate::zero_hour::format::ini::object_ini::ObjectIni;

/// An engine that makes two tenders and then an object no file names, one that names no car, and
/// a tender, each 40 long.
const RAILCARS: &str = "\
Object Engine
  Behavior = RailroadBehavior ModuleTag_01
    IsLocomotive = Yes
    CarriageTemplateName = Tender
    CarriageTemplateName = Tender
    CarriageTemplateName = Nothing
    CarriageTemplateName = Tender
  End
End
Object Lone
  Behavior = RailroadBehavior ModuleTag_01
    IsLocomotive = Yes
  End
End
Object Tender
  Behavior = RailroadBehavior ModuleTag_01
  End
End
";

fn point(x: i64, z: i64) -> [Num; 2] {
    [x, z].map(Num::int)
}

/// The waypoints of `points`, each of its name, its point and the place its link leads to.
fn waypoints<'a>(points: &[(&'a str, (i64, i64), Option<usize>)]) -> Vec<RailWaypoint<'a>> {
    (points.iter())
        .map(|&(name, (x, z), next)| RailWaypoint {
            name,
            at: point(x, z),
            next,
        })
        .collect()
}

/// A railcar of `object`, the map's unit `unit`, at `x` on the line z = 0, facing along x, of
/// `side`: its next car stands 40 behind it, within 40.
fn railcar<'a>(object: &'a IniObject, unit: usize, x: i64, side: &'a str) -> MapRailcar<'a> {
    MapRailcar {
        unit,
        object,
        at: point(x, 0),
        behind: point(x - 40, 0),
        reach: Num::int(40),
        side,
    }
}

/// A unit of the map named `name`, at (7, 9) and turned to 30°.
fn placed(name: &str) -> PlacedUnitData {
    let declared = |name: &str| DeclaredName::new(name).unwrap();
    PlacedUnitData {
        unit_type: declared("unit"),
        team: declared("neutral"),
        position: MapPoint::Ground(point(7, 9)),
        angle: Num::int(30),
        height: Num::ZERO,
        path: None,
        from: None,
        rail: None,
        variation: None,
        dead: false,
        name: Some(name.to_owned()),
        owner: None,
        params: BTreeMap::new(),
    }
}

/// The units named `names` of `trains` in line, each by its name, its rail and its owner.
fn lined<'a>(trains: &MapTrains<'a>, names: &[&'a str]) -> Vec<(String, Option<u32>, &'a str)> {
    let units = SidedUnits {
        units: names.iter().map(|name| placed(name)).collect(),
        owners: names.to_vec(),
    };
    let made = trains.line_up(units, |object| {
        let made = (object != "Nothing").then(|| PlacedUnitData {
            position: MapPoint::Ground(point(0, 0)),
            angle: Num::ZERO,
            ..placed(object)
        });
        Ok::<_, Infallible>(made)
    });
    let SidedUnits { units, owners } = made.unwrap();
    for unit in &units {
        assert_eq!(unit.position, MapPoint::Ground(point(7, 9)));
        assert_eq!(unit.angle, Num::int(30));
    }
    (units.into_iter().zip(owners))
        .map(|(unit, owner)| (unit.name.unwrap(), unit.rail, owner))
        .collect()
}

#[test]
fn a_trains_line_runs_from_the_waypoint_nearest_its_engine_by_each_ones_first_link() {
    // An engine at (1, 0) starts at the waypoint at the origin, the nearest; the line goes on to
    // (100, 0), a station, twice there as two waypoints are, on to a tunnel's mouth at (100, 50)
    // and back to the first, which closes it; the waypoint at (−50, 0), whose link leads into the
    // line, is none of it. Without its last link it ends at the tunnel's, and with one that leads
    // back to the station it ends there too, as no line runs into itself.
    let objects = ObjectIni::of(&[RAILCARS]);
    let engine = objects.named("Lone").unwrap();
    let line = |last: Option<usize>| {
        let waypoints = waypoints(&[
            ("Before", (-50, 0), Some(1)),
            ("Start", (0, 0), Some(2)),
            ("First Station", (100, 0), Some(3)),
            ("Second Station", (100, 0), Some(4)),
            ("East_Tunnel", (100, 50), last),
        ]);
        MapTrains::of(&[railcar(engine, 0, 1, "side")], &waypoints).lines
    };
    let open = RailLineData {
        points: [(0, 0), (100, 0), (100, 50)]
            .map(|(x, z)| MapPoint::Ground(point(x, z)))
            .to_vec(),
        closed: false,
        stops: vec![1],
        covered: vec![2],
    };
    let closed = RailLineData {
        closed: true,
        ..open.clone()
    };
    assert_eq!(line(Some(1)), [closed]);
    assert_eq!(line(Some(2)), line(None));
    assert_eq!(line(None), [open]);
    // An engine nearest a waypoint of no link stands on no line.
    let alone = waypoints(&[("Alone", (0, 0), None)]);
    let trains = MapTrains::of(&[railcar(engine, 0, 1, "side")], &alone);
    assert_eq!(trains.lines, []);
    assert_eq!(
        lined(&trains, &["lone"]),
        [("lone".to_owned(), None, "lone")]
    );
}

#[test]
fn a_trains_cars_are_those_placed_behind_it_else_those_its_engine_makes() {
    // The map's units: a car at 60, 20 from the place behind the second engine's car, the first
    // engine at 1,000, a tank, the second engine at 200, and cars at 150 and 170, 10 from the place
    // behind the second engine, at 160, each, of which the first is taken, and one at 90 of another
    // side, which none takes. Behind the car at 150 the place is 110, 40 short of which lies none of
    // its side but the one at 70 at the limit; behind that, 30, 30 from none but the one at 60,
    // within 40; behind that no more. The first engine finds none and makes its two tenders, up to
    // the object no file names.
    let objects = ObjectIni::of(&[RAILCARS]);
    let [engine, lone, tender] = ["Engine", "Lone", "Tender"].map(|name| objects.named(name));
    let [engine, lone, tender] = [engine, lone, tender].map(Option::unwrap);
    let way = waypoints(&[("Start", (0, 0), Some(1)), ("End", (5000, 0), None)]);
    let cars = [
        railcar(tender, 0, 60, "side"),
        railcar(engine, 1, 1000, "side"),
        railcar(engine, 3, 200, "side"),
        railcar(tender, 4, 150, "side"),
        railcar(tender, 5, 170, "side"),
        railcar(tender, 6, 90, "other"),
        railcar(tender, 7, 70, "side"),
    ];
    let trains = MapTrains::of(&cars, &way);
    assert_eq!(trains.lines.len(), 2);
    let names = [
        "sixty", "first", "tank", "second", "near", "by", "other", "seventy",
    ];
    let on = |name: &str, rail: u32, owner: &'static str| (name.to_owned(), Some(rail), owner);
    let off = |name: &'static str| (name.to_owned(), None, name);
    assert_eq!(
        lined(&trains, &names),
        [
            on("first", 0, "first"),
            on("Tender", 0, "first"),
            on("Tender", 0, "first"),
            off("tank"),
            on("second", 1, "second"),
            on("near", 1, "near"),
            on("seventy", 1, "seventy"),
            on("sixty", 1, "sixty"),
            off("by"),
            off("other"),
        ]
    );
    // An engine that names no car looks for none.
    let cars = [
        railcar(lone, 0, 200, "side"),
        railcar(tender, 1, 160, "side"),
    ];
    let trains = MapTrains::of(&cars, &way);
    assert_eq!(
        lined(&trains, &["lone", "tender"]),
        [on("lone", 0, "lone"), off("tender")]
    );
}
