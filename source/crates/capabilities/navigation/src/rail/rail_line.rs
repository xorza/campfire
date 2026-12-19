use campfire_math::{Num, Rounding, Vec3};
use campfire_units::Facing;

/// A rail line of the map, by the distance along it from its first point, on the ground plane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RailLine {
    /// Its points, a closed line's first again at its end.
    points: Vec<Vec3>,
    /// How far along it each point lies, the last its length.
    starts: Vec<Num>,
    closed: bool,
    /// How far along it each of its stops lies.
    stops: Vec<Num>,
    /// Whether the stretch from each point to the next is covered.
    covered: Vec<bool>,
}

/// A rail line's data, each point placed: whether the last leads on to the first, and the places
/// of its stops and of its covered points among its points.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RailLineOf<'a> {
    pub(crate) points: Vec<Vec3>,
    pub(crate) closed: bool,
    pub(crate) stops: &'a [u32],
    pub(crate) covered: &'a [u32],
}

/// A point of a line: where it lies, and the stretch it lies on, by the place of its first point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LinePoint {
    point: Vec3,
    stretch: usize,
}

/// Where a car stands on a line: its center, the way it faces, none where the line is shorter than
/// a step, and whether it is off its line: its rear before the start of an open line, past its
/// end, or on a covered stretch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CarPlace {
    pub(crate) center: Vec3,
    pub(crate) facing: Option<Facing>,
    pub(crate) offstage: bool,
}

impl RailLine {
    /// The longest line: a 32nd of the numbers' range, so a car's place behind it and the step it
    /// takes past it fit a number.
    pub(crate) const LONGEST: Num = Num::from_bits(1 << 58);

    /// The line of `data`; none for fewer than two points, a point where the one before it lies, a
    /// stop or a covered point that is none of its points, or a line past `LONGEST`.
    pub(crate) fn new(data: RailLineOf<'_>) -> Option<Self> {
        let RailLineOf {
            mut points,
            closed,
            stops,
            covered: under,
        } = data;
        if points.len() < 2 {
            return None;
        }
        let place = |&at: &u32| usize::try_from(at).ok().filter(|&at| at < points.len());
        let stops: Vec<usize> = stops.iter().map(place).collect::<Option<_>>()?;
        let under: Vec<usize> = under.iter().map(place).collect::<Option<_>>()?;
        if closed {
            points.push(points[0]);
        }
        let mut starts = Vec::with_capacity(points.len());
        let mut length = Num::ZERO;
        starts.push(length);
        for pair in points.windows(2) {
            let step = pair[0].ground_offset(pair[1]).length();
            if step == Num::ZERO {
                return None;
            }
            length = length.checked_add(step).filter(|&at| at <= Self::LONGEST)?;
            starts.push(length);
        }
        let mut covered = vec![false; points.len() - 1];
        for at in under {
            // The last point of an open line leads nowhere.
            if let Some(covered) = covered.get_mut(at) {
                *covered = true;
            }
        }
        Some(Self {
            stops: stops.into_iter().map(|at| starts[at]).collect(),
            points,
            starts,
            closed,
            covered,
        })
    }

    pub(crate) fn length(&self) -> Num {
        *self.starts.last().expect("a line has two points")
    }

    /// Whether a car whose rear lies `rear` along it is past its end, which a closed line has not.
    pub(crate) fn ended(&self, rear: Num) -> bool {
        !self.closed && rear >= self.length()
    }

    /// `distance` along it, a closed line's within its length, so a car that goes round it stays
    /// within the numbers' range.
    pub(crate) fn wrapped(&self, distance: Num) -> Num {
        if self.closed {
            Num::from_bits(distance.to_bits().rem_euclid(self.length().to_bits()))
        } else {
            distance
        }
    }

    /// Whether a stop lies past `from` and at or before `to`, less than its length past it.
    pub(crate) fn stops_between(&self, from: Num, to: Num) -> bool {
        let step = to - from;
        let from = self.wrapped(from);
        let to = from + step;
        let passes = |stop: Num| from < stop && stop <= to;
        self.stops
            .iter()
            .any(|&stop| passes(stop) || (self.closed && passes(stop + self.length())))
    }

    /// The place of a car whose front lies `front` along it and whose rear `rear`: each end on the
    /// line, as a car's two bogies stand on its track, its center halfway between.
    pub(crate) fn place(&self, front: Num, rear: Num) -> CarPlace {
        let [ahead, behind] = [front, rear].map(|distance| self.at(distance));
        let [from, to] = if ahead.stretch == behind.stretch {
            // The stretch's own way, so a car on one keeps its facing to the bit.
            [self.points[behind.stretch], self.points[behind.stretch + 1]]
        } else {
            [behind.point, ahead.point]
        };
        let way = from.ground_offset(to);
        let half = |from: Num, to: Num| from + (to - from) * Num::HALF;
        let center = Vec3::new(
            half(behind.point.x, ahead.point.x),
            Num::ZERO,
            half(behind.point.z, ahead.point.z),
        );
        CarPlace {
            center,
            facing: Facing::along([way.x, way.z]),
            offstage: self.covered[behind.stretch]
                || (!self.closed && (rear < Num::ZERO || rear >= self.length())),
        }
    }

    /// The point `distance` along it, an open line's nearest end for one past it.
    fn at(&self, distance: Num) -> LinePoint {
        let distance = self.wrapped(distance).clamp(Num::ZERO, self.length());
        let past = self.starts.partition_point(|&start| start <= distance);
        let stretch = (past - 1).min(self.covered.len() - 1);
        let [from, to] = [self.points[stretch], self.points[stretch + 1]];
        let along = distance - self.starts[stretch];
        let step = self.starts[stretch + 1] - self.starts[stretch];
        let part = |from: Num, to: Num| {
            let part = (to - from).checked_mul_div(along, step, Rounding::NearestEven);
            from + part.expect("a part of a stretch is within it")
        };
        LinePoint {
            point: Vec3::new(part(from.x, to.x), Num::ZERO, part(from.z, to.z)),
            stretch,
        }
    }
}

#[cfg(test)]
mod tests {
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
}
