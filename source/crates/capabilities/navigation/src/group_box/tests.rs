use super::*;

#[test]
fn a_group_keeps_its_shape_only_on_a_move_away_from_its_box() {
    // Three units at (1, 2), (4, 6) and (2, 3): the box runs from (1, 2) to (4, 6), its center
    // (2.5, 4). A goal of (20, 10) lies outside, so each goes to its offset from the center
    // added to the goal: (−1.5, −2) → (18.5, 8), (1.5, 2) → (21.5, 12), (−0.5, −1) →
    // (19.5, 9). Bounds of ±21 m take the second to x = 21.
    let int = Num::int;
    let half = |value: i64| Num::int(value) / 2;
    let units = [
        Vec3::from((int(1), 0, int(2))),
        Vec3::from((int(4), 0, int(6))),
        Vec3::from((int(2), 0, int(3))),
    ];
    let group = GroupBox::of(units).unwrap();
    assert_eq!(group.center(), [half(5), int(4)]);
    let bounds = Bounds::new([int(-21), int(-21)], [int(21), int(21)]).unwrap();
    let whole = units.map(|position| GroupMember {
        position,
        reach: None,
    });
    let goals = whole.map(|unit| group.goal_of(unit, [int(20), int(10)], bounds));
    assert_eq!(
        goals,
        [[half(37), int(8)], [int(21), int(12)], [half(39), int(9)]]
    );
    // A goal inside the box or on its edge is every unit's goal.
    for inside in [[int(3), int(5)], [int(1), int(2)], [int(4), int(4)]] {
        assert!(
            whole
                .iter()
                .all(|&unit| group.goal_of(unit, inside, bounds) == inside)
        );
    }
    // Just past the edge, the shape holds again.
    let past = [int(4) + Num::from_bits(1), int(4)];
    assert_ne!(group.goal_of(whole[0], past, bounds), past);
    // A kept goal holds the shape wherever the goal lies: inside the box at (3, 5), each goes to
    // (1.5, 3), (4.5, 7) and (2.5, 4); outside, as a move's goal does.
    assert_eq!(
        whole.map(|unit| group.kept_goal(unit, [int(3), int(5)], bounds)),
        [[half(3), int(3)], [half(9), int(7)], [half(5), int(4)]]
    );
    assert_eq!(
        whole.map(|unit| group.kept_goal(unit, [int(20), int(10)], bounds)),
        goals
    );
    // A reach of 1.5 m cuts the offsets of 2.5 m, (∓1.5, ∓2), to (∓0.9, ∓1.2), and keeps the
    // offset of (−0.5, −1), √1.25 m long: (19.1, 8.8), (20.9, 11.2) and (19.5, 9), each axis
    // rounded to the nearest 2⁻²⁴; a reach of none puts each at the goal.
    let reached = |reach: Num| {
        units.map(|position| {
            let unit = GroupMember {
                position,
                reach: Some(Distance::new(reach).unwrap()),
            };
            group.goal_of(unit, [int(20), int(10)], bounds)
        })
    };
    let tenths = |tenths: i64| Num::from_bits((tenths * (1 << 24) * 2 + 10) / 20);
    assert_eq!(
        reached(half(3)),
        [
            [tenths(191), tenths(88)],
            [tenths(209), tenths(112)],
            [half(39), int(9)]
        ]
    );
    assert_eq!(reached(Num::ZERO), [[int(20), int(10)]; 3]);
    assert_eq!(GroupBox::of([]), None);
}

#[test]
fn the_center_rounds_toward_negative_infinity() {
    // Ends 1 and 2 bits apart: (−1 + 0) / 2 = −½ bit rounds to −1 bit, (0 + 1) / 2 = ½ to 0.
    let bit = Num::from_bits;
    let group = GroupBox::of([
        Vec3::from((bit(-1), 0, bit(0))),
        Vec3::from((bit(0), 0, bit(1))),
    ])
    .unwrap();
    assert_eq!(group.center(), [bit(-1), bit(0)]);
}
