use std::num::NonZeroU8;

use campfire_geometry::Bounds;
use campfire_math::Num;
use campfire_units::Facing;

use crate::formation_data::FormationData;
use crate::run_course::{Laid, RunCourse};
use crate::run_edge::RunEdge;

/// Square bounds of `half` meters each way from the origin.
const fn square(half: i64) -> Bounds {
    Bounds::new([Num::int(-half); 2], [Num::int(half); 2]).unwrap()
}

/// The course of a run `lead` meters back of `count` aircraft `spacing` apart, from the origin
/// toward the origin, in bounds 100 m each way, at a step of 4 m a tick.
fn course(lead: i64, count: u8, spacing: i64) -> RunCourse {
    RunCourse {
        lead: Num::int(lead),
        formation: FormationData {
            count: NonZeroU8::new(count).unwrap(),
            spacing: Num::int(spacing),
            ..FormationData::default()
        },
        edge: [Num::ZERO; 2],
        target: [Num::ZERO; 2],
        bounds: square(100),
        step: Num::int(4),
    }
}

/// The aircraft `course` lays from the play area's side nearest `source` toward `target`.
fn laid(course: RunCourse, source: [i64; 2], target: [i64; 2]) -> Vec<Laid> {
    let (source, target) = (source.map(Num::int), target.map(Num::int));
    let mut laid = Vec::new();
    let course = RunCourse {
        edge: RunEdge::NearSource.point(square(50), source, target),
        target,
        ..course
    };
    course.lay(|aircraft| laid.push(aircraft));
    laid
}

/// The lead at `[x, z]` facing `degrees`, `ticks` from its start.
const fn at(x: i64, z: i64, degrees: i64, ticks: u64) -> Laid {
    arm(0, [0, 0], [x, z], degrees, ticks)
}

/// Aircraft `index`, `offset` off the lead, at `[x, z]` facing `degrees`, `ticks` from its start.
const fn arm(index: u8, offset: [i64; 2], [x, z]: [i64; 2], degrees: i64, ticks: u64) -> Laid {
    Laid {
        index,
        offset: [Num::int(offset[0]), Num::int(offset[1])],
        at: [Num::int(x), Num::int(z)],
        facing: Facing::of(Num::int(degrees)),
        ticks,
    }
}

#[test]
fn a_run_starts_at_the_nearest_edge_lead_back_in_its_v_and_enters_the_bounds_as_it_would_fly() {
    // From (0, 40) the play area's nearest side is the most z, 10 off: the edge is (0, 50), and
    // toward (0, −20) the aircraft face 90°, along −z, so `d` is (0, 1). The lead starts 46 back,
    // at (0, 96), within the bounds; the first arm, odd, at (0, 50) + ((0, 1) + (1, 0)) × 10 +
    // (0, 46) = (10, 106), 6 past the bounds, which it enters after ⌈6 / 4⌉ = 2 ticks, at
    // (10, 98); the second, even, (−10, 10) off, at (−10, 98) after as many.
    assert_eq!(
        laid(course(46, 3, 10), [0, 40], [0, -20]),
        [
            at(0, 96, 90, 0),
            arm(1, [10, 10], [10, 98], 90, 2),
            arm(2, [-10, 10], [-10, 98], 90, 2)
        ]
    );
    // From (45, 0), the most x, 5 off: toward the origin the aircraft face 180°, `d` is (1, 0),
    // and the odd arm stands ((1, 0) + (0, −1)) × 10 off the edge (50, 0), within the bounds.
    assert_eq!(
        laid(course(0, 2, 10), [45, 0], [0, 0]),
        [at(50, 0, 180, 0), arm(1, [10, -10], [60, -10], 180, 0)]
    );
    // An edge at the target faces 0°, along +x, and lays the lead there.
    assert_eq!(laid(course(0, 1, 0), [0, 40], [0, 50]), [at(0, 50, 0, 0)]);
    // Arms 150 m off the edge (0, 50) along x lie beside the bounds, which they never enter.
    assert_eq!(
        laid(course(0, 3, 150), [0, 40], [0, -20]),
        [at(0, 50, 90, 0)]
    );
    // The lead 60 back starts at (0, 110), 10 past the bounds, which it never enters with no
    // step; 40 back, at (0, 90), it needs none.
    let still = |lead| RunCourse {
        step: Num::ZERO,
        ..course(lead, 1, 0)
    };
    assert_eq!(laid(still(60), [0, 40], [0, -20]), []);
    assert_eq!(laid(still(40), [0, 40], [0, -20]), [at(0, 90, 90, 0)]);
}
