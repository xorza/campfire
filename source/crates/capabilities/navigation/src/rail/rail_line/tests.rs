use super::*;

fn point(x: i64, z: i64) -> Vec3 {
    Vec3::new(Num::int(x), Num::ZERO, Num::int(z))
}

/// The square of four points, 40 m a side, from the origin along `x` and then along `z`.
fn square(closed: bool, stops: &[u32], covered: &[u32]) -> Option<RailLine> {
    RailLine::new(RailLineOf {
        points: vec![point(0, 0), point(40, 0), point(40, 40), point(0, 40)],
        closed,
        stops,
        covered,
    })
}

fn place(line: &RailLine, front: i64, rear: i64) -> (Vec3, Option<i64>, bool) {
    let CarPlace {
        center,
        facing,
        offstage,
    } = line.place(Num::int(front), Num::int(rear));
    let degrees = facing.map(|facing| facing.degrees().to_int().unwrap());
    (center, degrees, offstage)
}

#[test]
fn a_car_stands_with_both_ends_on_its_line_and_faces_from_its_rear_to_its_front() {
    // Open, 120 m long. On one side of 10 to 30 m it stands at 20 m, facing along x, 0°;
    // round the first corner from 30 to 50 m it stands between (30, 0) and (40, 10), at
    // (35, 5), facing 45° from x toward z, which is 315°; on the second side it faces along z,
    // 270°. Before the start its ends are the start's, its facing the first side's, and it is
    // off it; so it is once its rear reaches the end.
    let open = square(false, &[], &[]).unwrap();
    assert_eq!(open.length(), Num::int(120));
    assert_eq!(place(&open, 30, 10), (point(20, 0), Some(0), false));
    assert_eq!(place(&open, 50, 30), (point(35, 5), Some(315), false));
    assert_eq!(place(&open, 70, 50), (point(40, 20), Some(270), false));
    assert_eq!(place(&open, 0, -20), (point(0, 0), Some(0), true));
    assert_eq!(place(&open, 20, 0), (point(10, 0), Some(0), false));
    assert_eq!(place(&open, 140, 120), (point(0, 40), Some(180), true));
    assert!(!open.ended(Num::int(119)));
    assert!(open.ended(Num::int(120)));
    // Closed, 160 m long: a car behind the start is on its last side, and no car ends.
    let closed = square(true, &[], &[]).unwrap();
    assert_eq!(closed.length(), Num::int(160));
    assert_eq!(place(&closed, 0, -20), (point(0, 10), Some(90), false));
    assert_eq!(place(&closed, 190, 170), (point(20, 0), Some(0), false));
    assert!(!closed.ended(Num::int(200)));
    assert_eq!(closed.wrapped(Num::int(170)), Num::int(10));
    assert_eq!(closed.wrapped(Num::int(-20)), Num::int(140));
    assert_eq!(open.wrapped(Num::int(170)), Num::int(170));
}

#[test]
fn a_car_whose_rear_is_on_a_covered_stretch_is_off_it() {
    // The second side covered, from 40 to 80 m.
    let line = square(false, &[], &[1]).unwrap();
    let offstage = |front, rear| line.place(Num::int(front), Num::int(rear)).offstage;
    assert!(!offstage(59, 39));
    assert!(offstage(60, 40));
    assert!(offstage(99, 79));
    assert!(!offstage(100, 80));
}

#[test]
fn a_stop_is_passed_once_whichever_side_of_a_closed_lines_start_it_lies() {
    let between =
        |line: &RailLine, from: i64, to: i64| line.stops_between(Num::int(from), Num::int(to));
    // The second point, 40 m along.
    let open = square(false, &[1], &[]).unwrap();
    assert!(between(&open, 39, 40));
    assert!(!between(&open, 40, 45));
    assert!(!between(&open, 30, 39));
    // The first point of a closed line lies at 0 and at 160 m.
    let closed = square(true, &[0], &[]).unwrap();
    assert!(between(&closed, 158, 160));
    assert!(between(&closed, -2, 3));
    assert!(!between(&closed, 160, 163));
    assert!(!between(&closed, 0, 5));
}

#[test]
fn a_front_passes_each_point_that_opens_a_stretch_once() {
    let passes =
        |line: &RailLine, from: i64, to: i64| line.passes_point(Num::int(from), Num::int(to));
    // Open, its second side covered: the points begin stretches at 0, 40 and 80 m, the one at
    // 40 m of the covered one; the last, at 120 m, begins none.
    let open = square(false, &[], &[1]).unwrap();
    assert!(passes(&open, -1, 0));
    assert!(!passes(&open, 0, 39));
    assert!(!passes(&open, 39, 40));
    assert!(passes(&open, 79, 80));
    assert!(passes(&open, 30, 90));
    assert!(!passes(&open, 80, 80));
    assert!(!passes(&open, 119, 125));
    // Closed: its fronts wrap, so one from 158 m on to 3 m went 5 m over its start at 160 m,
    // and one standing passed nothing.
    let closed = square(true, &[], &[]).unwrap();
    assert!(passes(&closed, 158, 3));
    assert!(passes(&closed, 158, 160));
    assert!(!passes(&closed, 0, 5));
    assert!(!passes(&closed, 41, 41));
    assert!(passes(&closed, 119, 120));
}

#[test]
fn a_line_needs_two_points_apart_and_its_stops_and_covers_among_them() {
    let line = |points: Vec<Vec3>| {
        RailLine::new(RailLineOf {
            points,
            closed: false,
            stops: &[],
            covered: &[],
        })
    };
    assert_eq!(line(vec![point(0, 0)]), None);
    assert_eq!(line(vec![point(0, 0), point(5, 0), point(5, 0)]), None);
    assert!(line(vec![point(0, 0), point(5, 0)]).is_some());
    assert_eq!(square(false, &[4], &[]), None);
    assert_eq!(square(false, &[], &[4]), None);
    // The last point of an open line covers nothing, as it leads nowhere.
    assert_eq!(square(false, &[], &[3]), square(false, &[], &[]));
}
