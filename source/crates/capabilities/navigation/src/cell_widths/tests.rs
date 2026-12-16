use super::*;

#[test]
fn a_walkers_room_is_as_wide_as_the_least_diameters_its_own_reaches() {
    // Zero Hour's widths: above 10 m two cells, from 27 three, from 37 four, from 47 five.
    let above_ten = Num::int(10) + Num::EPSILON;
    let widths = CellWidths::new(vec![above_ten, Num::int(27), Num::int(37), Num::int(47)]);
    let widths = widths.unwrap();
    let width = |radius: Num| widths.width(Distance::new(radius).unwrap());
    // A diameter of exactly 10 is one cell, one bit more two; 13.5 is a diameter of 27.
    assert_eq!(width(Num::int(5)), 1);
    assert_eq!(width(Num::int(5) + Num::EPSILON), 2);
    assert_eq!(width(Num::ZERO), 1);
    assert_eq!(width(Num::int(13) + Num::HALF - Num::EPSILON), 2);
    assert_eq!(width(Num::int(13) + Num::HALF), 3);
    assert_eq!(width(Num::int(18)), 3);
    assert_eq!(width(Num::int(23) + Num::HALF), 5);
    assert_eq!(width(Num::int(60)), 5);
    // No width at all keeps every walker in one cell.
    assert_eq!(
        CellWidths::new(Vec::new())
            .unwrap()
            .width(Distance::new(Num::int(60)).unwrap()),
        1
    );
    // A width not above the one before, one of no diameter, or too many, is refused.
    let refused = [
        vec![Num::int(10), Num::int(10)],
        vec![Num::ZERO, Num::int(10)],
        (1..=9).map(Num::int).collect(),
    ];
    for least in refused {
        assert_eq!(CellWidths::new(least), Err(NavigationDataError::RoomWidths));
    }
    assert!(CellWidths::new((1..=8).map(Num::int).collect()).is_ok());
}
