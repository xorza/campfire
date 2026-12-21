use std::sync::Arc;

use super::*;
use crate::map::ground::{CellSplit, Ground};
use crate::map::height_grid::HeightGrid;
use crate::map::map_book::MapBook;
use crate::map::map_space::MapSpace;

fn at(x: i64, y: i64, z: i64) -> Vec3 {
    Vec3::new(Num::int(x), Num::int(y), Num::int(z))
}

/// A deck 10 m long from (`x`, 0) along `x` and 4 m wide, flat at `height`.
fn deck(x: i64, height: i64) -> Deck {
    let ends = [x, x + 10].map(|x| [Num::int(x), Num::ZERO]);
    Deck::new(ends[0], ends[1], Num::int(4), [Num::int(height); 2]).unwrap()
}

/// The decks over a map at 4 m: the map's at 6 m from x = 0 to 10, a unit's at 9 m from
/// x = 5 to 15, and one at 3 m, under the ground, from x = 20 to 30.
fn decks() -> (MatchGround, MatchDecks) {
    let samples = vec![4; 25];
    let grid = HeightGrid::new([Num::int(-20); 2], Num::int(20), Num::ONE, 5, samples).unwrap();
    let ground = MatchGround::of(&MapBook {
        space: Arc::new(MapSpace::Planar(
            Ground::new(grid, CellSplit::ZeroTwo, None).unwrap(),
        )),
        ..MapBook::default()
    });
    let mut decks = MatchDecks::of_map(&[deck(0, 6)]);
    decks.set_units([deck(5, 9), deck(20, 3)]);
    (ground, decks)
}

#[test]
fn a_point_is_on_the_highest_deck_over_it_or_on_the_ground() {
    let (ground, mut decks) = decks();
    let surface =
        |decks: &MatchDecks, x: i64, z: i64| decks.surface(&ground, [Num::int(x), Num::int(z)]);
    // 6 − 4 m over the ground on the map's deck, 9 − 4 m where the unit's lies over it.
    assert_eq!(surface(&decks, 2, 1), at(2, 2, 1));
    assert_eq!(surface(&decks, 7, 1), at(7, 5, 1));
    // Beside them, and on the deck under the ground.
    assert_eq!(surface(&decks, 7, 3), at(7, 0, 3));
    assert_eq!(surface(&decks, 25, 0), at(25, 0, 0));
    // Units take the place of the last, and a clear leaves the map's alone.
    decks.set_units([deck(5, 8)]);
    assert_eq!(surface(&decks, 7, 1), at(7, 4, 1));
    assert_eq!(surface(&decks, 25, 0), at(25, 0, 0));
    decks.clear();
    assert_eq!(decks, MatchDecks::of_map(&[deck(0, 6)]));
}

#[test]
fn a_shot_strays_onto_the_deck_over_its_point_unless_its_aim_stands_under_one() {
    let (ground, decks) = decks();
    let strayed = |aimed, x| decks.strayed(&ground, aimed, at(x, 0, 0));
    // Aimed on the deck, 2 m over the ground: onto it, onto the higher one, and off them.
    assert_eq!(strayed(at(2, 2, 0), 3), at(3, 2, 0));
    assert_eq!(strayed(at(2, 2, 0), 7), at(7, 5, 0));
    assert_eq!(strayed(at(2, 2, 0), -3), at(-3, 0, 0));
    // Aimed at the ground beside it, onto it; aimed under it, under it.
    assert_eq!(strayed(at(-3, 0, 0), 3), at(3, 2, 0));
    assert_eq!(strayed(at(2, 1, 0), 3), at(3, 0, 0));
    // In 3D space, at its point.
    let space = MatchGround::of(&MapBook {
        space: Arc::new(MapSpace::Spatial),
        ..MapBook::default()
    });
    let point = at(3, -7, 0);
    assert_eq!(decks.strayed(&space, at(2, 2, 0), point), point);
}

#[test]
fn a_height_is_over_the_highest_deck_the_point_does_not_stand_under() {
    let (ground, decks) = decks();
    let over = |x, y| decks.height_over(&ground, at(x, y, 0));
    // The map's deck 2 m over the ground, the unit's 5 m over it.
    assert_eq!([over(7, 8), over(7, 5)], [3, 0].map(Num::int));
    assert_eq!([over(7, 4), over(7, 2)], [2, 0].map(Num::int));
    assert_eq!(over(7, 1), Num::ONE);
    // Beside them, and over the deck under the ground.
    assert_eq!([over(-3, 8), over(25, 8)], [8, 8].map(Num::int));
}

#[test]
fn a_line_stops_at_the_first_deck_it_falls_through() {
    // Straight down at x = 7, where the unit's deck at 9 m lies over the map's at 6 m.
    let (_, decks) = decks();
    let met = |from: i64, to: i64| decks.fallen_through(at(7, from, 0), at(7, to, 0));
    assert_eq!(met(12, 0), Some(at(7, 9, 0)));
    assert_eq!(met(8, 0), Some(at(7, 6, 0)));
    assert_eq!(met(12, 9), None);
}
