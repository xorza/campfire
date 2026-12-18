use campfire_geometry::{Bounds, Grid};
use campfire_math::{Num, Vec3};

use crate::map::deck::{Deck, DeckProblem};

fn point(x: i64, z: i64) -> [Num; 2] {
    [Num::int(x), Num::int(z)]
}

/// A deck from (0, 0) to (10, 0), 4 m wide, rising from 1 m to 3 m.
fn deck() -> Deck {
    Deck::new(
        point(0, 0),
        point(10, 0),
        Num::int(4),
        [Num::int(1), Num::int(3)],
    )
    .unwrap()
}

#[test]
fn a_deck_needs_two_ends_within_the_bound_and_a_width() {
    let heights = [Num::ZERO; 2];
    let new = |from, to, width| Deck::new(from, to, width, heights);
    assert_eq!(
        new(point(1, 1), point(1, 1), Num::ONE),
        Err(DeckProblem::EndsMeet)
    );
    assert_eq!(
        new(point(0, 0), point(1, 0), Num::ZERO),
        Err(DeckProblem::Width)
    );
    assert_eq!(
        new(point(0, 0), point(1, 0), -Num::ONE),
        Err(DeckProblem::Width)
    );
    let far = Vec3::BOUND;
    let past = new([far + Num::ONE, Num::ZERO], point(0, 0), Num::int(4));
    assert_eq!(past, Err(DeckProblem::PastBound));
    let past = new(point(0, 0), [Num::ZERO, -far - Num::ONE], Num::int(4));
    assert_eq!(past, Err(DeckProblem::PastBound));
    assert!(new([far, Num::ZERO], point(0, 0), Num::ONE).is_ok());
}

#[test]
fn a_deck_rises_along_its_length_and_holds_its_end_heights_past_them() {
    let deck = deck();
    // Along is the distance on the axis, whatever the point's offset across it.
    assert_eq!(deck.place(point(5, 7)), [Num::int(5), Num::int(7)]);
    assert_eq!(deck.place(point(-3, 0)), [Num::int(-3), Num::ZERO]);
    // 1 m + (3 − 1) × 5 / 10 = 2 m at the middle, 1 + 2 × 2.5 / 10 = 1.5 m at 2.5 m.
    assert_eq!(deck.height_at(point(5, 0)), Num::int(2));
    assert_eq!(
        deck.height_at([Num::int(2) + Num::HALF, Num::ONE]),
        Num::int(3) / 2
    );
    assert_eq!(deck.height_at(point(-3, 0)), Num::int(1));
    assert_eq!(deck.height_at(point(12, 1)), Num::int(3));
    // Its surface's corners 2 m to each side, the left `+z` across the axis `+x`, from its
    // first end's left, at 1 m at its first end and 3 m at its last.
    let corner = |x, y, z| Vec3::new(Num::int(x), Num::int(y), Num::int(z));
    assert_eq!(
        deck.surface(),
        [
            corner(0, 1, 2),
            corner(10, 3, 2),
            corner(10, 3, -2),
            corner(0, 1, -2),
        ]
    );
}

#[test]
fn a_deck_holds_the_cells_it_reaches_lengthened_and_drawn_in_its_edges_in() {
    // The deck from (0, 0) to (10, 0), 4 m wide, on 1 m cells over (−4, −4) to (14, 4), 18 a
    // row: centers at x = i − 3.5 and z = j − 3.5. Its own cells: x from 0.5 to 9.5, z from −1.5
    // to 1.5, columns 4 to 13 of rows 2 to 5. Lengthened by 1 m and drawn in by 0.5 m: x from
    // −0.5 to 10.5, columns 3 to 14, z within 1.5, its edge, rows 2 to 5 still. Drawn in by 1.5
    // m: z within 0.5, its edge, rows 3 and 4. Drawn in by more than its half width, none.
    let deck = deck();
    let bounds = Bounds::new([Num::int(-4); 2], [Num::int(14), Num::int(4)]).unwrap();
    let grid = Grid::new(Num::ONE, bounds).unwrap();
    let cells = |lengthen: Num, inset: Num| {
        let mut cells = Vec::new();
        deck.cells(&grid, lengthen, inset, |cell| cells.push(cell));
        cells
    };
    let block = |columns: std::ops::RangeInclusive<usize>,
                 rows: std::ops::RangeInclusive<usize>| {
        rows.flat_map(|row| columns.clone().map(move |column| row * 18 + column))
            .collect::<Vec<usize>>()
    };
    assert_eq!(cells(Num::ZERO, Num::ZERO), block(4..=13, 2..=5));
    assert_eq!(cells(Num::ONE, Num::HALF), block(3..=14, 2..=5));
    assert_eq!(cells(Num::ZERO, Num::int(3) / 2), block(4..=13, 3..=4));
    assert_eq!(
        cells(Num::ZERO, Num::int(2) + Num::EPSILON),
        Vec::<usize>::new()
    );
    // Lengthened past the grid, it holds the grid's cells alone.
    assert_eq!(cells(Num::int(20), Num::ZERO), block(0..=17, 2..=5));
    // Its edges are in.
    assert!(deck.holds(point(10, 2), Num::ZERO, Num::ZERO));
    assert!(!deck.holds(point(10, 2), Num::ZERO, Num::EPSILON));
    assert!(!deck.holds(
        [Num::int(10) + Num::EPSILON, Num::ZERO],
        Num::ZERO,
        Num::ZERO
    ));
}

#[test]
fn decks_overlap_when_they_share_more_than_an_edge() {
    let deck = deck();
    let other = |from, to, width| Deck::new(from, to, Num::int(width), [Num::ZERO; 2]).unwrap();
    // Across its middle.
    assert!(deck.overlaps(&other(point(5, -5), point(5, 5), 2)));
    assert!(other(point(5, -5), point(5, 5), 2).overlaps(&deck));
    // Beside it, sharing its edge at z = 2.
    assert!(!deck.overlaps(&other(point(0, 3), point(10, 3), 2)));
    // A diagonal clear of its end at x = 10: its nearest corner lies past x = 11.
    assert!(!deck.overlaps(&other(point(12, -5), point(20, 3), 2)));
    // The same diagonal moved onto its end.
    assert!(deck.overlaps(&other(point(8, -5), point(16, 3), 2)));
}

#[test]
fn a_line_falls_through_a_deck_where_it_passes_from_on_or_above_it_to_under_it() {
    let deck = deck();
    let at = |x: i64, y: i64, z: i64| Vec3::new(Num::int(x), Num::int(y), Num::int(z));
    let middle = Some(at(5, 2, 0));
    for (from, to, met) in [
        // Straight down onto its middle, 2 m high, and from its surface itself.
        (at(5, 4, 0), at(5, 0, 0), middle),
        (at(5, 2, 0), at(5, 1, 0), middle),
        // Onto its surface and no further, up through it, and wholly over it.
        (at(5, 4, 0), at(5, 2, 0), None),
        (at(5, 0, 0), at(5, 4, 0), None),
        (at(0, 4, 0), at(10, 4, 0), None),
        // 2 m over its first end at 1 m and 2 m under its last at 3 m: half the way.
        (at(0, 3, 0), at(10, 1, 0), middle),
        // The same line from 10 m before its first end, and to 10 m past its last.
        (at(-10, 5, 0), at(10, 1, 0), middle),
        (at(0, 3, 0), at(20, -1, 0), middle),
        // Past its ends.
        (at(-1, 4, 0), at(-1, 0, 0), None),
        (at(11, 4, 0), at(11, 0, 0), None),
        // On its edge at z = 2, and half a meter past it: from z = 6 to −1 at x = 5, the line
        // meets the plane half the way, at z = 2.5.
        (at(5, 4, 2), at(5, 0, 2), Some(at(5, 2, 2))),
        (at(5, 4, 6), at(5, 0, -1), None),
    ] {
        assert_eq!(deck.fallen_through(from, to), met, "{from:?} to {to:?}");
    }
}
