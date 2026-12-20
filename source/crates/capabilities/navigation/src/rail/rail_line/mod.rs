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

    /// Whether a front that went on from `from` to `to` along it, each as a car's run gives it,
    /// passed the first point of a stretch that is not covered, as a car's wheels click over the
    /// point where its rail turns outside a tunnel (`RailroadBehavior::updatePositionTrackDistance`
    /// plays its `ClicketyClackSound` at each it enters off one); a closed line's front wraps past
    /// its end, and goes on less than its length.
    pub fn passes_point(&self, from: Num, to: Num) -> bool {
        let step = if self.closed {
            self.wrapped(to - from)
        } else {
            to - from
        };
        let from = self.wrapped(from);
        let to = from + step;
        let passes = |start: Num| from < start && start <= to;
        let open = (self.starts.iter().zip(&self.covered)).filter(|(_, covered)| !**covered);
        open.map(|(&start, _)| start)
            .any(|start| passes(start) || (self.closed && passes(start + self.length())))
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
mod tests;
