use campfire_geometry::{Bounds, Grid};
use campfire_math::{Distance, Num};
use campfire_units::Deck;

use crate::corridor::Corridor;

#[test]
fn a_deck_holds_a_walker_up_across_it_and_a_cell_past_its_corridor() {
    // On 1 m cells, a walker of a reach of 1 m has a corridor 1 + 2 m past each end, so the
    // deck from (0, 0) to (10, 0) holds it up from x = −4 to 14, and one of 2 m from −5, each
    // to its edges at z = ±2, its reach drawn in from neither.
    let point = |x: i64, z: i64| [Num::int(x), Num::int(z)];
    let deck = Deck::new(point(0, 0), point(10, 0), Num::int(4), [Num::ZERO; 2]).unwrap();
    let bounds = Bounds::new([Num::int(-8); 2], [Num::int(16); 2]).unwrap();
    let grid = Grid::new(Num::ONE, bounds).unwrap();
    let holds = |reach: i64, point| {
        let reach = Distance::new(Num::int(reach)).unwrap();
        let corridor = Corridor {
            deck: &deck,
            grid: &grid,
            reach,
        };
        corridor.holds_up(point)
    };
    assert!(holds(1, point(-4, 2)));
    assert!(holds(1, point(14, -2)));
    assert!(!holds(1, [Num::int(-4) - Num::EPSILON, Num::ZERO]));
    assert!(!holds(1, [Num::int(14) + Num::EPSILON, Num::ZERO]));
    assert!(!holds(1, [Num::int(5), Num::int(2) + Num::EPSILON]));
    assert!(holds(2, point(-5, 0)));
}
