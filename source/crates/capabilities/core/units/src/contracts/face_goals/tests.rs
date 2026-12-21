use campfire_math::Num;

use super::*;

#[test]
fn each_goal_drains_once() {
    let (first, second) = (
        Entity::from_raw_u32(1).unwrap(),
        Entity::from_raw_u32(2).unwrap(),
    );
    let (east, north) = (
        Facing::of(Num::ZERO),
        Facing::of(Num::from_int(90).unwrap()),
    );
    let mut goals = FaceGoals::default();
    goals.ask(second, north);
    goals.ask(first, east);
    // Each goal drains once, its unit's; their order is the entities' own, which the test
    // leaves aside.
    let mut drained: Vec<_> = goals.drain().collect();
    drained.sort_by_key(|goal| goal.unit.index());
    assert_eq!(
        drained,
        [
            FaceGoal {
                unit: first,
                way: east
            },
            FaceGoal {
                unit: second,
                way: north
            },
        ]
    );
    assert!(goals.is_clear());
}

#[test]
#[should_panic(expected = "unit 2v0 is asked to face twice in one tick")]
fn a_unit_asked_twice_in_one_tick_panics() {
    let (first, second) = (
        Entity::from_raw_u32(1).unwrap(),
        Entity::from_raw_u32(2).unwrap(),
    );
    let mut goals = FaceGoals::default();
    goals.ask(second, Facing::of(Num::ZERO));
    goals.ask(first, Facing::of(Num::ZERO));
    goals.ask(second, Facing::of(Num::ZERO));
    goals.drain().for_each(drop);
}
