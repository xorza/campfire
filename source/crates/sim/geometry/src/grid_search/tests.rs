use super::*;

#[test]
fn a_search_visits_the_steps_by_distance_then_by_angle_from_plus_x_toward_minus_z() {
    // Steps of 1 m round (10, 0, 10), within 1 step: the center, then the four at 1 m, from
    // +x through −z, −x and +z. Within 2 steps, the four at √2 m come next, from (+1, −1).
    let order = GridOrder::build();
    let visited = |steps| {
        let mut visited = Vec::new();
        let search = GridSearch {
            position: Vec3::new(Num::int(10), Num::ZERO, Num::int(10)),
            reach: GridReach::new(Num::ONE, steps).unwrap(),
        };
        let found = search.nearest(&order, |at| {
            visited.push([at.x, at.z].map(|axis| axis.to_int().unwrap() - 10));
            false
        });
        assert_eq!(found, None);
        visited
    };
    assert_eq!(visited(1), [[0, 0], [1, 0], [0, -1], [-1, 0], [0, 1]]);
    // A reach of no gap, or past the most steps, is refused where it is read; 128 is the
    // most.
    let gap = -Num::ONE;
    assert_eq!(GridReach::new(gap, 1), Err(GridReachError::Gap(gap)));
    assert_eq!(
        GridReach::new(Num::ZERO, 1),
        Err(GridReachError::Gap(Num::ZERO))
    );
    assert_eq!(
        GridReach::new(Num::ONE, 129),
        Err(GridReachError::Steps(129))
    );
    assert_eq!(GridReach::new(Num::ONE, 128).map(GridReach::steps), Ok(128));
    let two = visited(2);
    assert_eq!(two.len(), 13);
    assert_eq!(&two[5..9], [[1, -1], [-1, -1], [-1, 1], [1, 1]]);
    // A search of the most steps visits every step of the order, and a point past the bound
    // of the world, as the step toward `+x` from it, is none it tests.
    assert_eq!(visited(128).len(), 51_433);
    let far = GridSearch {
        position: Vec3::new(Vec3::BOUND, Num::ZERO, Num::ZERO),
        reach: GridReach::new(Num::ONE, 1).unwrap(),
    };
    let mut tested = Vec::new();
    let none = far.nearest(&order, |at| {
        tested.push([at.x - Vec3::BOUND, at.z].map(|axis| axis.to_int().unwrap()));
        false
    });
    assert_eq!(none, None);
    assert_eq!(tested, [[0, 0], [0, -1], [-1, 0], [0, 1]]);
}
